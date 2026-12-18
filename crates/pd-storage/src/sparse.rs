use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

use crate::error::Result;

/// Derives the `.pdpart` staging path beside the final target path.
pub fn staging_path_for(final_path: &Path) -> PathBuf {
    let mut os = final_path.as_os_str().to_os_string();
    os.push(".pdpart");
    PathBuf::from(os)
}

/// Platform-aware sparse/pre-allocated staging file supporting thread-safe positional writes.
pub struct SparseStagingFile {
    file: File,
    part_path: PathBuf,
    is_sparse: bool,
}

impl SparseStagingFile {
    /// Opens or creates `<part_path>`, marks it sparse on Windows NTFS (`FSCTL_SET_SPARSE`),
    /// and sets its logical size to `total_len` (when known).
    pub fn open_or_create(part_path: &Path, total_len: Option<u64>) -> Result<Self> {
        if let Some(parent) = part_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(part_path)?;

        let is_sparse = mark_sparse_if_supported(&file);
        if let Some(len) = total_len {
            if file.metadata()?.len() != len {
                file.set_len(len)?;
            }
        }

        Ok(Self {
            file,
            part_path: part_path.to_path_buf(),
            is_sparse,
        })
    }

    pub fn is_sparse(&self) -> bool {
        self.is_sparse
    }

    pub fn part_path(&self) -> &Path {
        &self.part_path
    }

    /// Writes `data` directly at `offset` without mutating a shared file seek cursor.
    pub fn write_all_at(&self, mut offset: u64, mut data: &[u8]) -> Result<()> {
        while !data.is_empty() {
            let written = platform_write_at(&self.file, data, offset)?;
            if written == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::WriteZero,
                    "failed to write byte chunk at offset",
                )
                .into());
            }
            offset += written as u64;
            data = &data[written..];
        }
        Ok(())
    }

    /// Reads up to `buf.len()` bytes starting at `offset` (used for resume overlap checks).
    pub fn read_exact_at(&self, mut offset: u64, mut buf: &mut [u8]) -> Result<()> {
        while !buf.is_empty() {
            let read = platform_read_at(&self.file, buf, offset)?;
            if read == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "unexpected EOF during overlap read",
                )
                .into());
            }
            offset += read as u64;
            let tmp = buf;
            buf = &mut tmp[read..];
        }
        Ok(())
    }

    pub fn sync_data(&self) -> Result<()> {
        self.file.sync_data()?;
        Ok(())
    }

    /// Flushes OS buffers and atomically renames `.pdpart` to `final_path`.
    pub fn finalize_atomic(self, final_path: &Path) -> Result<()> {
        self.file.sync_all()?;
        let part_path = self.part_path;
        drop(self.file);
        if let Some(parent) = final_path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        if final_path.exists() {
            fs::remove_file(final_path)?;
        }
        fs::rename(part_path, final_path)?;
        Ok(())
    }
}

#[cfg(windows)]
fn mark_sparse_if_supported(file: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_SPARSE;

    let mut bytes_returned: u32 = 0;
    // SAFETY: valid open file handle, no input/output buffers required for FSCTL_SET_SPARSE.
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_SPARSE,
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            0,
            &mut bytes_returned,
            std::ptr::null_mut(),
        )
    };
    ok != 0
}

#[cfg(not(windows))]
fn mark_sparse_if_supported(_file: &File) -> bool {
    false
}

#[cfg(windows)]
fn platform_write_at(file: &File, buf: &[u8], offset: u64) -> std::io::Result<usize> {
    use std::os::windows::fs::FileExt;
    file.seek_write(buf, offset)
}

#[cfg(not(windows))]
fn platform_write_at(file: &File, buf: &[u8], offset: u64) -> std::io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.write_at(buf, offset)
}

#[cfg(windows)]
fn platform_read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<usize> {
    use std::os::windows::fs::FileExt;
    file.seek_read(buf, offset)
}

#[cfg(not(windows))]
fn platform_read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.read_at(buf, offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn writes_out_of_order_offsets_and_renames_atomically() {
        let dir = tempdir().unwrap();
        let target = dir.path().join("payload.bin");
        let part = staging_path_for(&target);
        assert!(part.to_string_lossy().ends_with("payload.bin.pdpart"));

        let staging = SparseStagingFile::open_or_create(&part, Some(16)).unwrap();
        #[cfg(windows)]
        assert!(staging.is_sparse());

        staging.write_all_at(8, b"WORLD123").unwrap();
        staging.write_all_at(0, b"HELLO___").unwrap();

        let mut probe = [0u8; 4];
        staging.read_exact_at(8, &mut probe).unwrap();
        assert_eq!(&probe, b"WORL");

        staging.finalize_atomic(&target).unwrap();
        assert!(!part.exists());
        assert_eq!(fs::read(&target).unwrap(), b"HELLO___WORLD123");
    }
}
