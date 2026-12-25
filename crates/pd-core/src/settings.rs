use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    Direct,
    System,
    Manual,
}

impl Default for ProxyMode {
    fn default() -> Self {
        Self::Direct
    }
}

impl fmt::Display for ProxyMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Direct => write!(f, "Direct (No Proxy)"),
            Self::System => write!(f, "Use System / Env Proxy"),
            Self::Manual => write!(f, "Manual HTTP / SOCKS5 Proxy"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    AutoRename,
    Overwrite,
    Skip,
}

impl Default for ConflictPolicy {
    fn default() -> Self {
        Self::AutoRename
    }
}

impl fmt::Display for ConflictPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AutoRename => write!(f, "Auto-Rename  file (1).ext"),
            Self::Overwrite => write!(f, "Overwrite Existing"),
            Self::Skip => write!(f, "Skip If Exists"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedSmoothing {
    Instant,
    Balanced,
    UltraSmooth,
}

impl Default for SpeedSmoothing {
    fn default() -> Self {
        Self::Balanced
    }
}

impl fmt::Display for SpeedSmoothing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Instant => write!(f, "Responsive (0.5s window)"),
            Self::Balanced => write!(f, "Balanced (1.5s rolling)"),
            Self::UltraSmooth => write!(f, "Consistent (3.0s rolling)"),
        }
    }
}

impl SpeedSmoothing {
    /// Exponential smoothing factor (alpha per 250ms tick) and sliding-window buckets (250ms each).
    pub fn window_buckets(self) -> usize {
        match self {
            Self::Instant => 2,
            Self::Balanced => 6,
            Self::UltraSmooth => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleDays {
    EveryDay,
    Weekdays,
    Weekends,
}

impl Default for ScheduleDays {
    fn default() -> Self {
        Self::EveryDay
    }
}

impl fmt::Display for ScheduleDays {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EveryDay => write!(f, "Every Day"),
            Self::Weekdays => write!(f, "Weekdays (Mon-Fri)"),
            Self::Weekends => write!(f, "Weekends (Sat-Sun)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnCompleteAction {
    DoNothing,
    PauseAll,
    ExitApp,
    SleepPc,
    ShutdownPc,
}

impl Default for OnCompleteAction {
    fn default() -> Self {
        Self::DoNothing
    }
}

impl fmt::Display for OnCompleteAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DoNothing => write!(f, "Do Nothing (Notify only)"),
            Self::PauseAll => write!(f, "Pause Queue & Idle"),
            Self::ExitApp => write!(f, "Exit PD Manager"),
            Self::SleepPc => write!(f, "Sleep Computer"),
            Self::ShutdownPc => write!(f, "Shutdown PC (30s warning)"),
        }
    }
}

fn default_pictures_folder() -> String {
    default_downloads_base()
        .join("Pictures")
        .to_string_lossy()
        .into_owned()
}

fn default_captured_extensions() -> String {
    "ZIP RAR 7Z TAR GZ XZ EXE MSI ISO DMG APK MP4 MKV WEBM MP3 FLAC JPG JPEG PNG WEBP GIF PDF BIN TORRENT"
        .into()
}

fn default_legacy_config_version() -> u32 {
    1
}

const LATEST_CONFIG_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CategoryFolders {
    pub compressed: String,
    pub programs: String,
    pub video: String,
    pub audio: String,
    pub pictures: String,
    pub documents: String,
}

impl CategoryFolders {
    pub fn for_base(base: &Path) -> Self {
        Self {
            compressed: base.join("Compressed").to_string_lossy().into_owned(),
            programs: base.join("Programs").to_string_lossy().into_owned(),
            video: base.join("Video").to_string_lossy().into_owned(),
            audio: base.join("Music").to_string_lossy().into_owned(),
            pictures: base.join("Pictures").to_string_lossy().into_owned(),
            documents: base.join("Documents").to_string_lossy().into_owned(),
        }
    }
}

impl Default for CategoryFolders {
    fn default() -> Self {
        Self::for_base(&default_downloads_base())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleConfig {
    pub start_enabled: bool,
    pub start_hour: u8,
    pub start_minute: u8,
    pub stop_enabled: bool,
    pub stop_hour: u8,
    pub stop_minute: u8,
    pub days: ScheduleDays,
    pub resume_paused_on_start: bool,
    pub on_complete: OnCompleteAction,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            start_enabled: false,
            start_hour: 2,
            start_minute: 0,
            stop_enabled: false,
            stop_hour: 6,
            stop_minute: 0,
            days: ScheduleDays::EveryDay,
            resume_paused_on_start: false,
            on_complete: OnCompleteAction::DoNothing,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    #[serde(default = "default_legacy_config_version")]
    pub config_version: u32,
    // General
    pub dark_theme: bool,
    pub launch_on_startup: bool,
    pub minimize_to_tray: bool,
    pub show_completion_toast: bool,
    pub play_completion_sound: bool,
    pub confirm_delete: bool,
    pub default_delete_files_on_remove: bool,
    pub show_sidebar: bool,
    pub show_inspector: bool,

    // Locations & Categories
    pub default_save_dir: String,
    pub temp_staging_dir: String,
    pub auto_categorize: bool,
    pub categories: CategoryFolders,
    pub conflict_policy: ConflictPolicy,

    // Connections & Speed
    pub default_connections: usize,
    pub max_concurrent_downloads: usize,
    pub dynamic_segmentation: bool,
    pub enable_aimd: bool,
    pub min_split_kb: u64,
    pub global_limit_enabled: bool,
    pub global_limit_mbps: f64,
    pub connect_timeout_secs: u64,
    pub read_timeout_secs: u64,
    pub max_retries: u32,
    pub retry_delay_secs: u64,
    pub tls_profile: String,
    pub speed_smoothing: SpeedSmoothing,

    // File Types & Protection
    pub captured_extensions: String,
    pub min_capture_size_mb: u64,
    pub ignored_domains: String,
    pub html_block_page_guard: bool,
    pub auto_verify_sha256: bool,

    // Proxy & Network
    pub proxy_mode: ProxyMode,
    pub proxy_url: String,
    pub proxy_username: String,
    pub proxy_password: String,
    pub forward_extension_headers: bool,

    // Scheduler
    pub schedule: ScheduleConfig,

    // Storage & Bridge
    pub bridge_port: u16,
    pub ram_cache_mb: usize,
    pub segment_flush_kb: usize,
    pub use_ntfs_sparse: bool,
}

fn default_downloads_base() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return PathBuf::from(profile).join("Downloads");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join("Downloads");
    }
    std::env::temp_dir()
}

impl Default for AppSettings {
    fn default() -> Self {
        let base = default_downloads_base();
        Self {
            config_version: LATEST_CONFIG_VERSION,
            dark_theme: false,
            launch_on_startup: false,
            minimize_to_tray: true,
            show_completion_toast: true,
            play_completion_sound: false,
            confirm_delete: true,
            default_delete_files_on_remove: true,
            show_sidebar: true,
            show_inspector: true,
            default_save_dir: base.to_string_lossy().into_owned(),
            temp_staging_dir: String::new(),
            auto_categorize: true,
            categories: CategoryFolders::for_base(&base),
            conflict_policy: ConflictPolicy::AutoRename,
            default_connections: 16,
            max_concurrent_downloads: 3,
            dynamic_segmentation: true,
            enable_aimd: true,
            min_split_kb: 256,
            global_limit_enabled: false,
            global_limit_mbps: 25.0,
            connect_timeout_secs: 15,
            read_timeout_secs: 20,
            max_retries: 8,
            retry_delay_secs: 2,
            tls_profile: "chrome".into(),
            speed_smoothing: SpeedSmoothing::Balanced,
            captured_extensions: default_captured_extensions(),
            min_capture_size_mb: 0,
            ignored_domains: "localhost, 127.0.0.1".into(),
            html_block_page_guard: true,
            auto_verify_sha256: true,
            proxy_mode: ProxyMode::Direct,
            proxy_url: String::new(),
            proxy_username: String::new(),
            proxy_password: String::new(),
            forward_extension_headers: true,
            schedule: ScheduleConfig::default(),
            bridge_port: 17420,
            ram_cache_mb: 32,
            segment_flush_kb: 1024,
            use_ntfs_sparse: true,
        }
    }
}

impl AppSettings {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings: Self = serde_json::from_str(&raw).unwrap_or_default();
        // Upgrade v1 configs once so IDM-style lazy category folders (Compressed/Documents/Video/Music/Pictures/Programs) work out of the box.
        if settings.config_version < LATEST_CONFIG_VERSION {
            if settings.config_version < 2 {
                settings.auto_categorize = true;
            }
            if settings.categories.pictures.trim().is_empty() {
                let base = if settings.default_save_dir.trim().is_empty() {
                    default_downloads_base()
                } else {
                    PathBuf::from(settings.default_save_dir.trim())
                };
                settings.categories.pictures = base.join("Pictures").to_string_lossy().into_owned();
            }
            if !settings.captured_extensions.to_ascii_uppercase().contains("JPG") {
                settings.captured_extensions = default_captured_extensions();
            } else if !settings
                .captured_extensions
                .to_ascii_uppercase()
                .contains("TORRENT")
            {
                if settings.captured_extensions.trim().is_empty() {
                    settings.captured_extensions = default_captured_extensions();
                } else {
                    settings.captured_extensions.push_str(" TORRENT");
                }
            }
            settings.config_version = LATEST_CONFIG_VERSION;
            let _ = settings.save(path);
        }
        if settings.categories.pictures.trim().is_empty() {
            settings.categories.pictures = default_pictures_folder();
        }
        settings
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(&tmp, body)?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn global_limit_bps(&self) -> Option<u64> {
        if !self.global_limit_enabled || self.global_limit_mbps <= 0.0 {
            None
        } else {
            Some((self.global_limit_mbps * 1_048_576.0).round() as u64)
        }
    }

    pub fn resolve_save_dir_for(&self, filename: &str) -> PathBuf {
        let base = if self.default_save_dir.trim().is_empty() {
            default_downloads_base()
        } else {
            PathBuf::from(self.default_save_dir.trim())
        };
        if !self.auto_categorize {
            return base;
        }
        let ext = Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        let pick = match ext.as_str() {
            "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "zst" | "bz2" | "tgz" | "tbz2" => {
                &self.categories.compressed
            }
            "exe" | "msi" | "msix" | "appx" | "iso" | "img" | "dmg" | "pkg" | "deb" | "rpm"
            | "apk" | "appimage" => &self.categories.programs,
            "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "wmv" | "m4v" | "mpeg" | "mpg"
            | "ts" => &self.categories.video,
            "mp3" | "flac" | "wav" | "aac" | "ogg" | "opus" | "m4a" | "wma" => {
                &self.categories.audio
            }
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" | "heic"
            | "tif" | "tiff" => &self.categories.pictures,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "epub"
            | "md" | "rtf" => &self.categories.documents,
            _ => return base,
        };
        if pick.trim().is_empty() {
            base
        } else {
            PathBuf::from(pick.trim())
        }
    }
}

/// Resolves an output file path according to the user's duplicate-file policy.
/// Returns `None` when `ConflictPolicy::Skip` and the destination file already exists.
pub fn resolve_conflict_path(target: &Path, policy: ConflictPolicy) -> Option<PathBuf> {
    if !target.exists() {
        return Some(target.to_path_buf());
    }
    match policy {
        ConflictPolicy::Overwrite => Some(target.to_path_buf()),
        ConflictPolicy::Skip => None,
        ConflictPolicy::AutoRename => {
            let parent = target.parent().unwrap_or_else(|| Path::new("."));
            let fname = target
                .file_name()
                .and_then(|s| s.to_str())
                .map(crate::guard::sanitize_filename)
                .unwrap_or_else(|| "download.bin".to_string());
            let (stem, ext) = crate::guard::split_safe_extension(&fname);
            for idx in 1u32..=9999 {
                let candidate_name = format!("{stem} ({idx}){ext}");
                let candidate = parent.join(candidate_name);
                if !candidate.exists() {
                    return Some(candidate);
                }
            }
            Some(parent.join(fname))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn settings_persist_and_apply_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");

        let mut cfg = AppSettings::default();
        cfg.dark_theme = true;
        cfg.default_connections = 12;
        cfg.global_limit_enabled = true;
        cfg.global_limit_mbps = 40.5;
        cfg.proxy_mode = ProxyMode::Manual;
        cfg.proxy_url = "http://127.0.0.1:8888".into();
        cfg.schedule.start_enabled = true;
        cfg.schedule.start_hour = 3;
        cfg.schedule.start_minute = 30;
        cfg.save(&path).unwrap();

        let reloaded = AppSettings::load_or_default(&path);
        assert!(reloaded.dark_theme);
        assert_eq!(reloaded.default_connections, 12);
        assert_eq!(reloaded.proxy_mode, ProxyMode::Manual);
        assert_eq!(reloaded.proxy_url, "http://127.0.0.1:8888");
        assert!(reloaded.schedule.start_enabled);
        assert_eq!((reloaded.schedule.start_hour, reloaded.schedule.start_minute), (3, 30));
        assert!(reloaded.global_limit_bps().is_some());

        // Legacy v1 JSON lacking config_version & pictures migrates once to v2 IDM auto-categorize defaults
        let v1_path = dir.path().join("legacy_v1.json");
        fs::write(&v1_path, r#"{"auto_categorize": false, "default_save_dir": "C:\\DL"}"#).unwrap();
        let migrated = AppSettings::load_or_default(&v1_path);
        assert_eq!(migrated.config_version, LATEST_CONFIG_VERSION);
        assert!(migrated.auto_categorize);
        assert!(!migrated.categories.pictures.is_empty());

        // Explicit user disable after v2/v3 must remain disabled and preserve custom list
        let mut custom = migrated;
        custom.auto_categorize = false;
        custom.save(&v1_path).unwrap();
        let reloaded_custom = AppSettings::load_or_default(&v1_path);
        assert!(!reloaded_custom.auto_categorize);
        assert!(reloaded_custom
            .captured_extensions
            .to_ascii_uppercase()
            .contains("TORRENT"));

        // Legacy v2 JSON without TORRENT migrates once to include TORRENT without overriding auto_categorize
        let v2_path = dir.path().join("legacy_v2.json");
        fs::write(
            &v2_path,
            r#"{"config_version":2,"auto_categorize":false,"captured_extensions":"ZIP RAR JPG"}"#,
        )
        .unwrap();
        let migrated_v2 = AppSettings::load_or_default(&v2_path);
        assert_eq!(migrated_v2.config_version, LATEST_CONFIG_VERSION);
        assert!(!migrated_v2.auto_categorize);
        assert!(migrated_v2.captured_extensions.contains("TORRENT"));
    }

    #[test]
    fn categorizes_by_extension_and_resolves_conflicts() {
        let dir = tempdir().unwrap();
        let mut cfg = AppSettings::default();
        cfg.default_save_dir = dir.path().to_string_lossy().into_owned();
        cfg.categories = CategoryFolders::for_base(dir.path());
        cfg.auto_categorize = true;

        assert_eq!(cfg.resolve_save_dir_for("movie.mkv"), dir.path().join("Video"));
        assert_eq!(
            cfg.resolve_save_dir_for("archive.tar.gz"),
            dir.path().join("Compressed")
        );
        assert_eq!(cfg.resolve_save_dir_for("notes.pdf"), dir.path().join("Documents"));
        assert_eq!(cfg.resolve_save_dir_for("photo.jpg"), dir.path().join("Pictures"));
        assert_eq!(cfg.resolve_save_dir_for("track.mp3"), dir.path().join("Music"));
        assert!(!dir.path().join("Pictures").exists(), "folders must be created lazily on download, not settings init");

        let existing = dir.path().join("test.zip");
        fs::write(&existing, b"123").unwrap();
        assert_eq!(resolve_conflict_path(&existing, ConflictPolicy::Skip), None);
        assert_eq!(
            resolve_conflict_path(&existing, ConflictPolicy::Overwrite),
            Some(existing.clone())
        );
        assert_eq!(
            resolve_conflict_path(&existing, ConflictPolicy::AutoRename),
            Some(dir.path().join("test (1).zip"))
        );
    }
}
