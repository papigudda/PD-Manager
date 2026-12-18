use serde::{Deserialize, Serialize};

use crate::error::{CoreError, Result};

const EOCD_SIG: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const CENTRAL_FILE_SIG: u32 = 0x0201_4b50;
const LOCAL_FILE_SIG: u32 = 0x0403_4b50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EocdLocation {
    pub central_dir_offset: u64,
    pub central_dir_size: u64,
    pub entry_count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteZipEntry {
    pub name: String,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
    pub compression_method: u16,
    pub crc32: u32,
    pub local_header_offset: u64,
}

/// Locates the End of Central Directory record inside the tail bytes of a ZIP archive.
pub fn parse_eocd(tail: &[u8]) -> Result<EocdLocation> {
    if tail.len() < 22 {
        return Err(CoreError::RemoteZipInvalid("tail shorter than 22 bytes".into()));
    }
    for pos in (0..=tail.len() - 22).rev() {
        if tail[pos..pos + 4] == EOCD_SIG {
            let comment_len = u16::from_le_bytes([tail[pos + 20], tail[pos + 21]]) as usize;
            if pos + 22 + comment_len == tail.len() {
                let entry_count = u16::from_le_bytes([tail[pos + 10], tail[pos + 11]]);
                let cd_size = u32::from_le_bytes([
                    tail[pos + 12],
                    tail[pos + 13],
                    tail[pos + 14],
                    tail[pos + 15],
                ]) as u64;
                let cd_offset = u32::from_le_bytes([
                    tail[pos + 16],
                    tail[pos + 17],
                    tail[pos + 18],
                    tail[pos + 19],
                ]) as u64;
                return Ok(EocdLocation {
                    central_dir_offset: cd_offset,
                    central_dir_size: cd_size,
                    entry_count,
                });
            }
        }
    }
    Err(CoreError::RemoteZipInvalid("EOCD signature not found".into()))
}

/// Parses Central Directory records fetched via an HTTP `Range` request.
pub fn parse_central_directory(cd: &[u8]) -> Result<Vec<RemoteZipEntry>> {
    let mut entries = Vec::new();
    let mut cursor = 0usize;

    while cursor + 46 <= cd.len() {
        let sig = u32::from_le_bytes([cd[cursor], cd[cursor + 1], cd[cursor + 2], cd[cursor + 3]]);
        if sig != CENTRAL_FILE_SIG {
            return Err(CoreError::RemoteZipInvalid(format!(
                "invalid central directory header signature at {cursor}"
            )));
        }

        let compression_method = u16::from_le_bytes([cd[cursor + 10], cd[cursor + 11]]);
        let crc32 = u32::from_le_bytes([
            cd[cursor + 16],
            cd[cursor + 17],
            cd[cursor + 18],
            cd[cursor + 19],
        ]);
        let compressed_size = u32::from_le_bytes([
            cd[cursor + 20],
            cd[cursor + 21],
            cd[cursor + 22],
            cd[cursor + 23],
        ]) as u64;
        let uncompressed_size = u32::from_le_bytes([
            cd[cursor + 24],
            cd[cursor + 25],
            cd[cursor + 26],
            cd[cursor + 27],
        ]) as u64;
        let name_len = u16::from_le_bytes([cd[cursor + 28], cd[cursor + 29]]) as usize;
        let extra_len = u16::from_le_bytes([cd[cursor + 30], cd[cursor + 31]]) as usize;
        let comment_len = u16::from_le_bytes([cd[cursor + 32], cd[cursor + 33]]) as usize;
        let local_header_offset = u32::from_le_bytes([
            cd[cursor + 42],
            cd[cursor + 43],
            cd[cursor + 44],
            cd[cursor + 45],
        ]) as u64;

        let name_start = cursor + 46;
        let name_end = name_start + name_len;
        let next_cursor = name_end + extra_len + comment_len;
        if next_cursor > cd.len() {
            return Err(CoreError::RemoteZipInvalid("truncated central directory entry".into()));
        }

        let name = String::from_utf8_lossy(&cd[name_start..name_end]).into_owned();
        entries.push(RemoteZipEntry {
            name,
            compressed_size,
            uncompressed_size,
            compression_method,
            crc32,
            local_header_offset,
        });
        cursor = next_cursor;
    }

    Ok(entries)
}

/// Computes the byte range containing the local file header + payload for an entry.
pub fn entry_fetch_bounds(entry: &RemoteZipEntry) -> (u64, u64) {
    // 30 bytes fixed local header + generous filename/extra slack + compressed payload.
    let start = entry.local_header_offset;
    let end = start + 30 + entry.name.len() as u64 + 1024 + entry.compressed_size;
    (start, end)
}

/// Extracts payload bytes from a fetched local file header slice (supports Store method 0).
pub fn extract_local_entry_payload(slice: &[u8], entry: &RemoteZipEntry) -> Result<Vec<u8>> {
    if slice.len() < 30 {
        return Err(CoreError::RemoteZipInvalid("local header too short".into()));
    }
    let sig = u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
    if sig != LOCAL_FILE_SIG {
        return Err(CoreError::RemoteZipInvalid("missing local header PK\\x03\\x04".into()));
    }
    let name_len = u16::from_le_bytes([slice[26], slice[27]]) as usize;
    let extra_len = u16::from_le_bytes([slice[28], slice[29]]) as usize;
    let data_start = 30 + name_len + extra_len;
    let data_end = data_start + entry.compressed_size as usize;
    if data_end > slice.len() {
        return Err(CoreError::RemoteZipInvalid("truncated local entry payload".into()));
    }
    if entry.compression_method != 0 {
        return Err(CoreError::RemoteZipInvalid(format!(
            "unsupported compression method {} in selective extractor (Store method 0 supported)",
            entry.compression_method
        )));
    }
    Ok(slice[data_start..data_end].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_store_zip() -> Vec<u8> {
        let name = b"hello.txt";
        let data = b"PD Manager ZIP";
        let mut out = Vec::new();
        // Local file header
        out.extend_from_slice(&LOCAL_FILE_SIG.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // store
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name);
        out.extend_from_slice(data);

        let cd_offset = out.len() as u32;
        out.extend_from_slice(&CENTRAL_FILE_SIG.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(name);
        let cd_size = (out.len() as u32) - cd_offset;

        out.extend_from_slice(&EOCD_SIG);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn parses_eocd_central_directory_and_extracts_entry() {
        let zip = minimal_store_zip();
        let eocd = parse_eocd(&zip[zip.len() - 22..]).unwrap();
        assert_eq!(eocd.entry_count, 1);

        let cd_slice =
            &zip[eocd.central_dir_offset as usize..(eocd.central_dir_offset + eocd.central_dir_size) as usize];
        let entries = parse_central_directory(cd_slice).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "hello.txt");

        let payload = extract_local_entry_payload(&zip, &entries[0]).unwrap();
        assert_eq!(payload, b"PD Manager ZIP");
    }
}
