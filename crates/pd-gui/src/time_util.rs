use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use pd_core::{OnCompleteAction, ScheduleDays};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalClock {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// 0 = Sunday .. 6 = Saturday
    pub day_of_week: u16,
    pub epoch_secs: u64,
}

#[cfg(windows)]
pub fn current_local_clock() -> LocalClock {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct SystemTimeWin {
        wYear: u16,
        wMonth: u16,
        wDayOfWeek: u16,
        wDay: u16,
        wHour: u16,
        wMinute: u16,
        wSecond: u16,
        wMilliseconds: u16,
    }
    unsafe extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    }

    let mut st = SystemTimeWin {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    unsafe { GetLocalTime(&mut st) };
    let epoch_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    LocalClock {
        hour: (st.wHour as u8).min(23),
        minute: (st.wMinute as u8).min(59),
        second: (st.wSecond as u8).min(59),
        day_of_week: st.wDayOfWeek % 7,
        epoch_secs,
    }
}

#[cfg(not(windows))]
pub fn current_local_clock() -> LocalClock {
    let epoch_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let secs_of_day = epoch_secs % 86_400;
    let hour = (secs_of_day / 3600) as u8;
    let minute = ((secs_of_day % 3600) / 60) as u8;
    let second = (secs_of_day % 60) as u8;
    // 1970-01-01 was Thursday (4).
    let day_of_week = (((epoch_secs / 86_400) + 4) % 7) as u16;
    LocalClock {
        hour,
        minute,
        second,
        day_of_week,
        epoch_secs,
    }
}

pub fn matches_schedule_day(days: ScheduleDays, dow: u16) -> bool {
    match days {
        ScheduleDays::EveryDay => true,
        ScheduleDays::Weekdays => (1..=5).contains(&dow),
        ScheduleDays::Weekends => dow == 0 || dow == 6,
    }
}

pub fn seconds_until_next_hm(now: LocalClock, target_hour: u8, target_minute: u8) -> u64 {
    let now_s = (now.hour as u64) * 3600 + (now.minute as u64) * 60 + (now.second as u64);
    let target_s = ((target_hour % 24) as u64) * 3600 + ((target_minute % 60) as u64) * 60;
    if target_s >= now_s {
        target_s - now_s
    } else {
        86_400 - (now_s - target_s)
    }
}

pub fn format_duration_compact(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}h {:02}m", m)
    } else if m > 0 {
        format!("{m}m {:02}s", s)
    } else {
        format!("{s}s")
    }
}

pub fn format_clock_hm(hour: u8, minute: u8) -> String {
    format!("{:02}:{:02}", hour % 24, minute % 60)
}

#[cfg(windows)]
pub fn open_in_file_explorer(path_str: &str) {
    let p = Path::new(path_str);
    if p.exists() {
        let arg = format!("/select,\"{}\"", p.display());
        let _ = Command::new("explorer.exe").raw_arg_compat(&arg).spawn();
    } else if let Some(parent) = p.parent() {
        let _ = Command::new("explorer.exe").arg(parent).spawn();
    }
}

#[cfg(windows)]
trait CommandRawCompat {
    fn raw_arg_compat(&mut self, raw: &str) -> &mut Self;
}

#[cfg(windows)]
impl CommandRawCompat for Command {
    fn raw_arg_compat(&mut self, raw: &str) -> &mut Self {
        use std::os::windows::process::CommandExt;
        self.raw_arg(raw)
    }
}

#[cfg(not(windows))]
pub fn open_in_file_explorer(path_str: &str) {
    let p = Path::new(path_str);
    let target = if p.is_dir() {
        p
    } else {
        p.parent().unwrap_or(p)
    };
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(target).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(target).spawn();
}

#[cfg(windows)]
pub fn set_windows_autostart(enabled: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let quoted = format!("\"{}\" --background", exe.display());
            let _ = Command::new("reg.exe")
                .args(["add", run_key, "/v", "PDManager", "/t", "REG_SZ", "/d", &quoted, "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
    } else {
        let _ = Command::new("reg.exe")
            .args(["delete", run_key, "/v", "PDManager", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

pub const DEFAULT_EXTENSION_ID: &str = "gokhamgolipidcjmggfhehdmajhcdcad";

#[cfg(windows)]
pub fn register_native_messaging_host(data_dir: &Path, extra_ext_id: Option<&str>) -> Result<std::path::PathBuf, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut pdl_candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            pdl_candidates.push(dir.join("pdl.exe"));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        pdl_candidates.push(
            Path::new(&local)
                .join("Programs")
                .join("PDManager")
                .join("pdl.exe"),
        );
    }
    let pdl_exe = pdl_candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| "Could not locate pdl.exe alongside pd-manager.exe".to_string())?;

    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let wrapper_cmd = data_dir.join("pd-native-host.cmd");
    let wrapper_body = format!("@echo off\r\n\"{}\" native-host\r\n", pdl_exe.display());
    std::fs::write(&wrapper_cmd, wrapper_body).map_err(|e| e.to_string())?;

    let mut origins = vec![format!("chrome-extension://{DEFAULT_EXTENSION_ID}/")];
    if let Some(ext) = extra_ext_id.map(str::trim).filter(|s| !s.is_empty() && *s != DEFAULT_EXTENSION_ID) {
        origins.push(format!("chrome-extension://{ext}/"));
    }

    let manifest_json = format!(
        "{{\n  \"name\": \"com.pdmanager.host\",\n  \"description\": \"PD Manager (Power Download Manager) Native Messaging Host\",\n  \"path\": \"{}\",\n  \"type\": \"stdio\",\n  \"allowed_origins\": [{}]\n}}\n",
        wrapper_cmd.to_string_lossy().replace('\\', "\\\\"),
        origins
            .iter()
            .map(|o| format!("\"{o}\""))
            .collect::<Vec<_>>()
            .join(", ")
    );

    let manifest_path = data_dir.join("com.pdmanager.host.json");
    std::fs::write(&manifest_path, manifest_json).map_err(|e| e.to_string())?;

    let manifest_str = manifest_path.to_string_lossy().into_owned();
    for reg_key in [
        r"HKCU\Software\Google\Chrome\NativeMessagingHosts\com.pdmanager.host",
        r"HKCU\Software\Microsoft\Edge\NativeMessagingHosts\com.pdmanager.host",
    ] {
        let status = Command::new("reg.exe")
            .args(["add", reg_key, "/ve", "/t", "REG_SZ", "/d", &manifest_str, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("reg.exe failed for {reg_key}"));
        }
    }

    Ok(manifest_path)
}

#[cfg(not(windows))]
pub fn register_native_messaging_host(data_dir: &Path, _extra_ext_id: Option<&str>) -> Result<std::path::PathBuf, String> {
    Ok(data_dir.join("com.pdmanager.host.json"))
}

#[cfg(not(windows))]
pub fn set_windows_autostart(_enabled: bool) {}

#[cfg(windows)]
pub fn trigger_os_completion_action(action: OnCompleteAction) {
    match action {
        OnCompleteAction::SleepPc => {
            let _ = Command::new("rundll32.exe")
                .args(["powrprof.dll,SetSuspendState", "0,1,0"])
                .spawn();
        }
        OnCompleteAction::ShutdownPc => {
            let _ = Command::new("shutdown.exe")
                .args(["/s", "/t", "30", "/c", "PD Manager scheduled downloads completed."])
                .spawn();
        }
        _ => {}
    }
}

#[cfg(not(windows))]
pub fn trigger_os_completion_action(_action: OnCompleteAction) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_schedule_countdown_and_day_masks() {
        let now = LocalClock {
            hour: 23,
            minute: 50,
            second: 0,
            day_of_week: 5, // Friday
            epoch_secs: 0,
        };
        assert_eq!(seconds_until_next_hm(now, 23, 55), 300);
        assert_eq!(seconds_until_next_hm(now, 0, 5), 900);
        assert_eq!(format_duration_compact(3665), "1h 01m");
        assert_eq!(format_duration_compact(75), "1m 15s");
        assert!(matches_schedule_day(ScheduleDays::Weekdays, 5));
        assert!(!matches_schedule_day(ScheduleDays::Weekends, 5));
        assert!(matches_schedule_day(ScheduleDays::Weekends, 0));
    }
}
