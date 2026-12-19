#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;

pub const GUI_INSTANCE_MUTEX: &str = r"Local\PDManager_SingleInstance_v1";
pub const BRIDGE_LAUNCHER_MUTEX: &str = r"Local\PDManager_BridgeLauncher_v1";

#[derive(Debug)]
pub struct NamedMutexGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
    #[cfg(windows)]
    owned: bool,
}

#[cfg(windows)]
unsafe impl Send for NamedMutexGuard {}

#[cfg(windows)]
impl Drop for NamedMutexGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;
        unsafe {
            if self.owned {
                ReleaseMutex(self.handle);
            }
            CloseHandle(self.handle);
        }
    }
}

#[derive(Debug)]
pub enum MutexAcquire {
    Acquired(NamedMutexGuard),
    AlreadyExists,
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Attempts to create and immediately take ownership of a named OS mutex.
/// Returns `AlreadyExists` if another process already holds the mutex.
#[cfg(windows)]
pub fn try_acquire_named_mutex(name: &str) -> MutexAcquire {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let wide = to_wide_null(name);
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, wide.as_ptr()) };
    let err = unsafe { GetLastError() };

    if handle.is_null() {
        // Fail closed (including ERROR_ACCESS_DENIED) rather than allowing a duplicate daemon.
        return MutexAcquire::AlreadyExists;
    }

    if err == ERROR_ALREADY_EXISTS {
        unsafe {
            CloseHandle(handle);
        }
        return MutexAcquire::AlreadyExists;
    }

    MutexAcquire::Acquired(NamedMutexGuard {
        handle,
        owned: true,
    })
}

#[cfg(not(windows))]
pub fn try_acquire_named_mutex(_name: &str) -> MutexAcquire {
    MutexAcquire::Acquired(NamedMutexGuard {})
}

/// Returns `true` if a named OS mutex currently exists in another process.
#[cfg(windows)]
pub fn named_mutex_exists(name: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED};
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};

    let wide = to_wide_null(name);
    let handle = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide.as_ptr()) };
    if !handle.is_null() {
        unsafe {
            CloseHandle(handle);
        }
        return true;
    }
    unsafe { GetLastError() == ERROR_ACCESS_DENIED }
}

#[cfg(not(windows))]
pub fn named_mutex_exists(_name: &str) -> bool {
    false
}

/// Acquires a named OS mutex, waiting up to `timeout_ms` if another process currently holds it.
#[cfg(windows)]
pub fn lock_named_mutex(name: &str, timeout_ms: u32) -> Option<NamedMutexGuard> {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

    let wide = to_wide_null(name);
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, wide.as_ptr()) };
    if handle.is_null() {
        return None;
    }

    let wait = unsafe { WaitForSingleObject(handle, timeout_ms) };
    if wait == WAIT_OBJECT_0 || wait == WAIT_ABANDONED {
        Some(NamedMutexGuard {
            handle,
            owned: true,
        })
    } else {
        unsafe {
            CloseHandle(handle);
        }
        None
    }
}

#[cfg(not(windows))]
pub fn lock_named_mutex(_name: &str, _timeout_ms: u32) -> Option<NamedMutexGuard> {
    Some(NamedMutexGuard {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_mutex_enforces_single_owner_and_releases_on_drop() {
        let name = format!(
            "Local\\PDManager_TestMutex_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );

        let guard = match try_acquire_named_mutex(&name) {
            MutexAcquire::Acquired(g) => g,
            MutexAcquire::AlreadyExists => panic!("fresh test mutex should not already exist"),
        };

        assert!(named_mutex_exists(&name));
        assert!(matches!(
            try_acquire_named_mutex(&name),
            MutexAcquire::AlreadyExists
        ));

        drop(guard);

        assert!(!named_mutex_exists(&name));
        assert!(matches!(
            try_acquire_named_mutex(&name),
            MutexAcquire::Acquired(_)
        ));
    }

    #[test]
    fn blocking_named_mutex_acquires_and_releases_cleanly() {
        let name = format!("Local\\PDManager_TestLock_{}", std::process::id());
        let g1 = lock_named_mutex(&name, 500).expect("acquire blocking lock");
        drop(g1);
        let g2 = lock_named_mutex(&name, 500).expect("re-acquire blocking lock after drop");
        drop(g2);
    }
}
