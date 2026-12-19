pub mod client;
pub mod engine;
pub mod error;
pub mod folder_picker;
pub mod guard;
pub mod instance_lock;
pub mod remote_zip;
pub mod scheduler;
pub mod settings;

pub use client::{
    build_http_client, build_http_client_with_config, extract_remote_zip_entry,
    inspect_remote_zip, probe_url, BrowserProfile, ClientConfig, PreflightInfo,
};
pub use engine::{
    DownloadEngine, DownloadRequest, DownloadSnapshot, DownloadStatus, EngineConfig,
    SegmentSnapshot, SegmentState,
};
pub use error::{CoreError, Result};
pub use folder_picker::pick_folder_dialog;
pub use instance_lock::{
    lock_named_mutex, named_mutex_exists, try_acquire_named_mutex, MutexAcquire, NamedMutexGuard,
    BRIDGE_LAUNCHER_MUTEX, GUI_INSTANCE_MUTEX,
};
pub use remote_zip::RemoteZipEntry;
pub use scheduler::{AimdController, EwmaTracker, TokenBucketLimiter};
pub use settings::{
    resolve_conflict_path, AppSettings, CategoryFolders, ConflictPolicy, OnCompleteAction,
    ProxyMode, ScheduleConfig, ScheduleDays, SpeedSmoothing,
};
