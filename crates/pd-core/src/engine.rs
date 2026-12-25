use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use futures_util::StreamExt;
use http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, RANGE, RETRY_AFTER};
use pd_storage::{
    encode_hex, epoch_now, sha256_file, staging_path_for, validate_resume_metadata, verify_sha256,
    ByteIntervalSet, ByteRange, PersistedStatus, PersistedTask, SparseStagingFile, StateStore,
    WriteCoalescer,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::{broadcast, mpsc, watch, Mutex, Notify, RwLock};
use wreq::Client;

use crate::client::{
    build_http_client_with_config, extract_remote_zip_entry, inspect_remote_zip, probe_url,
    to_header_map, BrowserProfile, ClientConfig, PreflightInfo,
};
use crate::error::{CoreError, Result};
use crate::guard::detect_html_block_page;
use crate::scheduler::{
    choose_proportional_steal, eta_seconds, ActiveSegmentInfo, AimdController, EwmaTracker,
    RollingSpeedMeter, TokenBucketLimiter,
};
use crate::settings::{resolve_conflict_path, AppSettings, ConflictPolicy, ProxyMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SegmentState {
    Active,
    Stealing,
    Done,
    Paused,
    Error,
}

impl SegmentState {
    fn to_u8(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::Stealing => 1,
            Self::Done => 2,
            Self::Paused => 3,
            Self::Error => 4,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Active,
            1 => Self::Stealing,
            2 => Self::Done,
            3 => Self::Paused,
            _ => Self::Error,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SegmentSnapshot {
    pub id: usize,
    pub start_byte: u64,
    pub end_byte: u64,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub state: SegmentState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Probing,
    Downloading,
    Paused,
    Queued,
    Expired,
    BlockedHtml,
    Error,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadSnapshot {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub origin_page_url: Option<String>,
    pub final_path: String,
    pub staging_path: String,
    pub status: DownloadStatus,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
    pub elapsed_secs: u64,
    pub scheduled_start_epoch: Option<u64>,
    pub connections_active: usize,
    pub connections_max: usize,
    pub aimd_mode: bool,
    pub range_supported: bool,
    pub etag: Option<String>,
    pub sha256: Option<String>,
    pub error_message: Option<String>,
    pub segments: Vec<SegmentSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadRequest {
    pub url: String,
    pub origin_page_url: Option<String>,
    pub save_dir: PathBuf,
    pub filename: Option<String>,
    pub connections: usize,
    pub aimd: bool,
    pub expected_sha256: Option<String>,
    pub tls_profile: String,
    pub headers: HashMap<String, String>,
    pub start_immediately: bool,
    #[serde(default)]
    pub scheduled_start_epoch: Option<u64>,
    #[serde(default)]
    pub auto_categorize: bool,
}

impl Default for DownloadRequest {
    fn default() -> Self {
        Self {
            url: String::new(),
            origin_page_url: None,
            save_dir: std::env::temp_dir(),
            filename: None,
            connections: 8,
            aimd: true,
            expected_sha256: None,
            tls_profile: "chrome".into(),
            headers: HashMap::new(),
            start_immediately: true,
            scheduled_start_epoch: None,
            auto_categorize: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub db_path: PathBuf,
    pub ram_cache_bytes: usize,
    pub segment_flush_bytes: usize,
    pub min_split_bytes: u64,
    pub global_limit_bps: Option<u64>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            db_path: std::env::temp_dir().join("pd-manager-state.sqlite"),
            ram_cache_bytes: 32 * 1024 * 1024,
            segment_flush_bytes: 1024 * 1024,
            min_split_bytes: 256 * 1024,
            global_limit_bps: None,
        }
    }
}

#[derive(Debug, Clone)]
struct RuntimeTuning {
    ram_cache_bytes: usize,
    segment_flush_bytes: usize,
    min_split_bytes: u64,
    max_concurrent_downloads: usize,
    dynamic_segmentation: bool,
    enable_aimd: bool,
    max_retries: u32,
    retry_delay_secs: u64,
    connect_timeout_secs: u64,
    read_timeout_secs: u64,
    html_block_page_guard: bool,
    auto_verify_sha256: bool,
    proxy_mode: ProxyMode,
    proxy_url: String,
    proxy_username: String,
    proxy_password: String,
    speed_smoothing_buckets: usize,
    conflict_policy: ConflictPolicy,
    temp_staging_dir: Option<PathBuf>,
}

impl RuntimeTuning {
    fn from_engine_config(cfg: &EngineConfig) -> Self {
        Self {
            ram_cache_bytes: cfg.ram_cache_bytes,
            segment_flush_bytes: cfg.segment_flush_bytes,
            min_split_bytes: cfg.min_split_bytes,
            max_concurrent_downloads: 4,
            dynamic_segmentation: true,
            enable_aimd: true,
            max_retries: 8,
            retry_delay_secs: 2,
            connect_timeout_secs: 15,
            read_timeout_secs: 25,
            html_block_page_guard: true,
            auto_verify_sha256: true,
            proxy_mode: ProxyMode::Direct,
            proxy_url: String::new(),
            proxy_username: String::new(),
            proxy_password: String::new(),
            speed_smoothing_buckets: 6,
            conflict_policy: ConflictPolicy::AutoRename,
            temp_staging_dir: None,
        }
    }

    fn client_config(&self, profile: BrowserProfile) -> ClientConfig {
        ClientConfig {
            profile,
            connect_timeout_secs: self.connect_timeout_secs,
            read_timeout_secs: self.read_timeout_secs,
            proxy_mode: self.proxy_mode,
            proxy_url: self.proxy_url.clone(),
            proxy_username: self.proxy_username.clone(),
            proxy_password: self.proxy_password.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ControlSignal {
    Run,
    Pause,
    Cancel,
}

struct TaskEntry {
    snapshot: DownloadSnapshot,
    request: DownloadRequest,
    intervals: ByteIntervalSet,
    last_modified: Option<String>,
    control_tx: watch::Sender<ControlSignal>,
    settled_notify: Arc<Notify>,
    worker_active: bool,
    worker_gen: u64,
}

struct WorkerAtomics {
    start: AtomicU64,
    next_offset: AtomicU64,
    end: AtomicU64,
    window_bytes: AtomicU64,
    speed_bps: AtomicU64,
    state: AtomicU8,
}

impl WorkerAtomics {
    fn new(start: u64, end: u64, state: SegmentState) -> Self {
        Self {
            start: AtomicU64::new(start),
            next_offset: AtomicU64::new(start),
            end: AtomicU64::new(end),
            window_bytes: AtomicU64::new(0),
            speed_bps: AtomicU64::new(0),
            state: AtomicU8::new(state.to_u8()),
        }
    }
}

struct WorkerSlice {
    id: usize,
    atomics: Arc<WorkerAtomics>,
    ewma: EwmaTracker,
}

struct WritePacket {
    offset: u64,
    data: Bytes,
}

struct FinishGuard(Arc<Notify>);
impl Drop for FinishGuard {
    fn drop(&mut self) {
        self.0.notify_waiters();
    }
}

/// Core multi-connection download orchestrator shared by CLI, GUI, and Bridge.
pub struct DownloadEngine {
    #[allow(dead_code)]
    config: EngineConfig,
    tuning: Arc<RwLock<RuntimeTuning>>,
    app_settings: Arc<RwLock<AppSettings>>,
    worker_clients: Mutex<HashMap<ClientConfig, Vec<Client>>>,
    store: Arc<Mutex<StateStore>>,
    limiter: Arc<TokenBucketLimiter>,
    tasks: Arc<RwLock<HashMap<String, TaskEntry>>>,
    events_tx: broadcast::Sender<DownloadSnapshot>,
    seq: AtomicU64,
}

impl DownloadEngine {
    pub fn open(config: EngineConfig) -> Result<Arc<Self>> {
        let store = StateStore::open(&config.db_path)?;
        let persisted = store.list_tasks()?;
        let (events_tx, _) = broadcast::channel(256);

        let mut initial = HashMap::new();
        for p in persisted {
            let status = match p.status {
                PersistedStatus::Downloading => DownloadStatus::Paused,
                PersistedStatus::Paused => DownloadStatus::Paused,
                PersistedStatus::Queued => DownloadStatus::Queued,
                PersistedStatus::Expired => DownloadStatus::Expired,
                PersistedStatus::BlockedHtml => DownloadStatus::BlockedHtml,
                PersistedStatus::Error => DownloadStatus::Error,
                PersistedStatus::Completed => DownloadStatus::Completed,
            };
            let downloaded = p.intervals.total_downloaded();
            let raw_filename = Path::new(&p.final_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("download.bin");
            let save_dir = Path::new(&p.final_path)
                .parent()
                .map(|d| d.to_path_buf())
                .unwrap_or_else(|| config.db_path.parent().unwrap_or(Path::new(".")).to_path_buf());
            let (filename, final_path_str, part_path_str) = if downloaded == 0
                && !Path::new(&p.final_path).exists()
                && !Path::new(&p.part_path).exists()
            {
                let safe_name = crate::guard::sanitize_filename(raw_filename);
                if safe_name != raw_filename {
                    let healed_final = save_dir.join(&safe_name);
                    let healed_part = if p
                        .part_path
                        .ends_with(&format!("{}.pdpart", p.id))
                    {
                        p.part_path.clone()
                    } else {
                        staging_path_for(&healed_final).to_string_lossy().into_owned()
                    };
                    (
                        safe_name,
                        healed_final.to_string_lossy().into_owned(),
                        healed_part,
                    )
                } else {
                    (raw_filename.to_string(), p.final_path.clone(), p.part_path.clone())
                }
            } else {
                (raw_filename.to_string(), p.final_path.clone(), p.part_path.clone())
            };
            let (tx, _) = watch::channel(ControlSignal::Pause);
            let snap = DownloadSnapshot {
                id: p.id.clone(),
                filename,
                url: p.url.clone(),
                origin_page_url: p.origin_page_url.clone(),
                final_path: final_path_str,
                staging_path: part_path_str,
                status,
                total_bytes: p.total_bytes,
                downloaded_bytes: downloaded,
                speed_bps: 0,
                eta_secs: None,
                elapsed_secs: 0,
                scheduled_start_epoch: None,
                connections_active: 0,
                connections_max: 8,
                aimd_mode: true,
                range_supported: true,
                etag: p.etag.clone(),
                sha256: p.sha256.clone(),
                error_message: p.error_message.clone(),
                segments: Vec::new(),
            };
            initial.insert(
                p.id,
                TaskEntry {
                    snapshot: snap,
                    request: DownloadRequest {
                        url: p.url,
                        origin_page_url: p.origin_page_url,
                        save_dir,
                        ..Default::default()
                    },
                    intervals: p.intervals,
                    last_modified: p.last_modified,
                    control_tx: tx,
                    settled_notify: Arc::new(Notify::new()),
                    worker_active: false,
                    worker_gen: 0,
                },
            );
        }

        let tuning = RuntimeTuning::from_engine_config(&config);
        Ok(Arc::new(Self {
            limiter: Arc::new(TokenBucketLimiter::new(config.global_limit_bps)),
            tuning: Arc::new(RwLock::new(tuning)),
            app_settings: Arc::new(RwLock::new(AppSettings::default())),
            worker_clients: Mutex::new(HashMap::new()),
            config,
            store: Arc::new(Mutex::new(store)),
            tasks: Arc::new(RwLock::new(initial)),
            events_tx,
            seq: AtomicU64::new(1),
        }))
    }

    pub async fn apply_settings(self: &Arc<Self>, s: &AppSettings) {
        self.limiter.set_limit(s.global_limit_bps());
        *self.app_settings.write().await = s.clone();
        {
            let mut t = self.tuning.write().await;
            t.ram_cache_bytes = s.ram_cache_mb.clamp(4, 256) * 1024 * 1024;
            t.segment_flush_bytes = s.segment_flush_kb.clamp(128, 8192) * 1024;
            t.min_split_bytes = s.min_split_kb.clamp(64, 16384) * 1024;
            t.max_concurrent_downloads = s.max_concurrent_downloads.clamp(1, 16);
            t.dynamic_segmentation = s.dynamic_segmentation;
            t.enable_aimd = s.enable_aimd;
            t.max_retries = s.max_retries.min(50);
            t.retry_delay_secs = s.retry_delay_secs.clamp(1, 30);
            t.connect_timeout_secs = s.connect_timeout_secs.clamp(3, 120);
            t.read_timeout_secs = s.read_timeout_secs.clamp(5, 300);
            t.html_block_page_guard = s.html_block_page_guard;
            t.auto_verify_sha256 = s.auto_verify_sha256;
            t.proxy_mode = s.proxy_mode;
            t.proxy_url = s.proxy_url.clone();
            t.proxy_username = s.proxy_username.clone();
            t.proxy_password = s.proxy_password.clone();
            t.speed_smoothing_buckets = s.speed_smoothing.window_buckets();
            t.conflict_policy = s.conflict_policy;
            t.temp_staging_dir = if s.temp_staging_dir.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(s.temp_staging_dir.trim()))
            };
        }
        self.promote_queued().await;
    }

    async fn get_worker_clients(
        &self,
        profile: BrowserProfile,
        tuning: &RuntimeTuning,
        count: usize,
    ) -> Result<Vec<Client>> {
        let cfg = tuning.client_config(profile);
        let needed = count.max(1);
        let mut cache = self.worker_clients.lock().await;
        if cache.len() > 8 && !cache.contains_key(&cfg) {
            cache.clear();
        }
        let pool = cache.entry(cfg.clone()).or_default();
        while pool.len() < needed {
            pool.push(build_http_client_with_config(&cfg)?);
        }
        Ok(pool[..needed].to_vec())
    }

    async fn get_client(&self, profile: BrowserProfile, tuning: &RuntimeTuning) -> Result<Client> {
        let mut list = self.get_worker_clients(profile, tuning, 1).await?;
        Ok(list.remove(0))
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DownloadSnapshot> {
        self.events_tx.subscribe()
    }

    pub fn set_bandwidth_limit(&self, limit_bps: Option<u64>) {
        self.limiter.set_limit(limit_bps);
    }

    pub fn bandwidth_limit(&self) -> Option<u64> {
        self.limiter.limit()
    }

    pub async fn list_snapshots(&self) -> Vec<DownloadSnapshot> {
        let guard = self.tasks.read().await;
        guard.values().map(|e| e.snapshot.clone()).collect()
    }

    pub async fn get_snapshot(&self, id: &str) -> Option<DownloadSnapshot> {
        let guard = self.tasks.read().await;
        guard.get(id).map(|e| e.snapshot.clone())
    }

    pub async fn recent_folders(&self, limit: usize) -> Result<Vec<String>> {
        let store = self.store.lock().await;
        Ok(store.recent_folders(limit)?)
    }

    pub async fn probe(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        suggested_filename: Option<&str>,
        tls_profile: &str,
    ) -> Result<PreflightInfo> {
        let tuning = self.tuning.read().await.clone();
        let client = self
            .get_client(BrowserProfile::from_label(tls_profile), &tuning)
            .await?;
        probe_url(&client, url, headers, suggested_filename).await
    }

    pub async fn inspect_zip(
        &self,
        url: &str,
        headers: &HashMap<String, String>,
        tls_profile: &str,
    ) -> Result<Vec<crate::RemoteZipEntry>> {
        let tuning = self.tuning.read().await.clone();
        let client = self
            .get_client(BrowserProfile::from_label(tls_profile), &tuning)
            .await?;
        inspect_remote_zip(&client, url, headers).await
    }

    /// Safely extracts selected Remote ZIP entries into `save_dir` with path-traversal protection.
    pub async fn extract_zip_entries(
        &self,
        url: &str,
        save_dir: &Path,
        entry_names: &[String],
        headers: &HashMap<String, String>,
        tls_profile: &str,
    ) -> Result<Vec<(String, PathBuf, u64)>> {
        let tuning = self.tuning.read().await.clone();
        let client = self
            .get_client(BrowserProfile::from_label(tls_profile), &tuning)
            .await?;
        let entries = inspect_remote_zip(&client, url, headers).await?;
        let mut results = Vec::new();
        for name in entry_names {
            let Some(entry) = entries.iter().find(|e| e.name == *name) else {
                continue;
            };
            let rel: PathBuf = Path::new(&entry.name)
                .components()
                .filter_map(|c| match c {
                    std::path::Component::Normal(s) => Some(s),
                    _ => None,
                })
                .collect();
            if rel.as_os_str().is_empty() {
                continue;
            }
            let out_path = save_dir.join(&rel);
            let bytes_written =
                extract_remote_zip_entry(&client, url, entry, &out_path, headers).await?;
            results.push((entry.name.clone(), out_path, bytes_written));
        }
        Ok(results)
    }

    /// Promotes ready queued tasks whose scheduled start time has arrived, up to `max_concurrent_downloads`.
    pub async fn promote_queued(self: &Arc<Self>) {
        let max_conc = self.tuning.read().await.max_concurrent_downloads;
        let now = epoch_now();
        let to_start: Vec<(String, u64)> = {
            let mut guard = self.tasks.write().await;
            let active_count = guard
                .values()
                .filter(|e| {
                    matches!(
                        e.snapshot.status,
                        DownloadStatus::Probing | DownloadStatus::Downloading
                    )
                })
                .count();
            if active_count >= max_conc {
                return;
            }
            let available = max_conc - active_count;
            let mut candidates: Vec<String> = guard
                .values()
                .filter(|e| {
                    e.snapshot.status == DownloadStatus::Queued
                        && e.request
                            .scheduled_start_epoch
                            .map(|t| t <= now)
                            .unwrap_or(e.request.start_immediately)
                })
                .map(|e| e.snapshot.id.clone())
                .collect();
            candidates.sort();
            candidates.truncate(available);
            let mut started = Vec::with_capacity(candidates.len());
            for cid in candidates {
                if let Some(entry) = guard.get_mut(&cid) {
                    let (tx, _) = watch::channel(ControlSignal::Run);
                    entry.control_tx = tx;
                    entry.request.start_immediately = true;
                    entry.request.scheduled_start_epoch = None;
                    entry.snapshot.scheduled_start_epoch = None;
                    entry.snapshot.status = DownloadStatus::Probing;
                    entry.snapshot.error_message = None;
                    entry.worker_active = true;
                    entry.worker_gen = entry.worker_gen.wrapping_add(1);
                    let _ = self.events_tx.send(entry.snapshot.clone());
                    started.push((cid, entry.worker_gen));
                }
            }
            started
        };

        for (id, worker_gen) in to_start {
            self.spawn_worker(id, worker_gen);
        }
    }

    fn compute_part_path(
        &self,
        id: &str,
        final_path: &Path,
        temp_staging_dir: Option<&Path>,
    ) -> PathBuf {
        match temp_staging_dir {
            Some(dir) if !dir.as_os_str().is_empty() => dir.join(format!("{id}.pdpart")),
            _ => staging_path_for(final_path),
        }
    }

    /// Enqueues a download request and starts execution if allowed by schedule & concurrency cap.
    pub async fn enqueue(self: &Arc<Self>, mut req: DownloadRequest) -> Result<DownloadSnapshot> {
        let id = format!(
            "pd-{}-{}",
            epoch_now(),
            self.seq.fetch_add(1, Ordering::Relaxed)
        );
        req.filename = req
            .filename
            .take()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| crate::guard::sanitize_filename(&s));
        let initial_name = req
            .filename
            .clone()
            .unwrap_or_else(|| crate::guard::extract_filename(None, &req.url));
        let tuning = self.tuning.read().await.clone();
        let initial_final = req.save_dir.join(&initial_name);
        let part_path =
            self.compute_part_path(&id, &initial_final, tuning.temp_staging_dir.as_deref());

        let now = epoch_now();
        let schedule_ready = req
            .scheduled_start_epoch
            .map(|ts| ts <= now)
            .unwrap_or(req.start_immediately);

        let should_start_now = {
            let guard = self.tasks.read().await;
            let active_count = guard
                .values()
                .filter(|e| {
                    matches!(
                        e.snapshot.status,
                        DownloadStatus::Probing | DownloadStatus::Downloading
                    )
                })
                .count();
            schedule_ready && active_count < tuning.max_concurrent_downloads
        };

        if schedule_ready {
            req.scheduled_start_epoch = None;
        }

        let initial_status = if should_start_now {
            DownloadStatus::Probing
        } else {
            DownloadStatus::Queued
        };
        let (control_tx, _) = watch::channel(if should_start_now {
            ControlSignal::Run
        } else {
            ControlSignal::Pause
        });

        let snapshot = DownloadSnapshot {
            id: id.clone(),
            filename: initial_name,
            url: req.url.clone(),
            origin_page_url: req.origin_page_url.clone(),
            final_path: initial_final.to_string_lossy().into_owned(),
            staging_path: part_path.to_string_lossy().into_owned(),
            status: initial_status,
            total_bytes: 0,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_secs: None,
            elapsed_secs: 0,
            scheduled_start_epoch: req.scheduled_start_epoch,
            connections_active: 0,
            connections_max: req.connections.clamp(1, 32),
            aimd_mode: req.aimd && tuning.enable_aimd,
            range_supported: true,
            etag: None,
            sha256: None,
            error_message: None,
            segments: Vec::new(),
        };

        {
            let store = self.store.lock().await;
            let _ = store.record_recent_folder(&req.save_dir.to_string_lossy());
            store.upsert_task(&PersistedTask {
                id: id.clone(),
                url: snapshot.url.clone(),
                origin_page_url: snapshot.origin_page_url.clone(),
                final_path: snapshot.final_path.clone(),
                part_path: snapshot.staging_path.clone(),
                total_bytes: 0,
                etag: None,
                last_modified: None,
                status: PersistedStatus::Queued,
                intervals: ByteIntervalSet::new(),
                sha256: None,
                error_message: None,
                updated_at_epoch: epoch_now(),
            })?;
        }

        let worker_gen = if should_start_now { 1 } else { 0 };
        {
            let mut guard = self.tasks.write().await;
            guard.insert(
                id.clone(),
                TaskEntry {
                    snapshot: snapshot.clone(),
                    request: req,
                    intervals: ByteIntervalSet::new(),
                    last_modified: None,
                    control_tx,
                    settled_notify: Arc::new(Notify::new()),
                    worker_active: should_start_now,
                    worker_gen,
                },
            );
        }

        let _ = self.events_tx.send(snapshot.clone());

        if should_start_now {
            self.spawn_worker(id, worker_gen);
        }

        Ok(snapshot)
    }

    pub async fn pause(self: &Arc<Self>, id: &str) -> Result<()> {
        {
            let mut guard = self.tasks.write().await;
            let entry = guard
                .get_mut(id)
                .ok_or_else(|| CoreError::TaskNotFound(id.into()))?;
            let _ = entry.control_tx.send(ControlSignal::Pause);
            if matches!(
                entry.snapshot.status,
                DownloadStatus::Downloading | DownloadStatus::Probing | DownloadStatus::Queued
            ) {
                entry.snapshot.status = DownloadStatus::Paused;
                entry.snapshot.speed_bps = 0;
                entry.snapshot.eta_secs = None;
                entry.snapshot.connections_active = 0;
                for seg in &mut entry.snapshot.segments {
                    seg.speed_bps = 0;
                    if matches!(seg.state, SegmentState::Active | SegmentState::Stealing) {
                        seg.state = SegmentState::Paused;
                    }
                }
            }
            let _ = self.events_tx.send(entry.snapshot.clone());
        }
        self.promote_queued().await;
        Ok(())
    }

    async fn wait_previous_worker_settled(&self, id: &str) -> Result<()> {
        let prev_notify = {
            let guard = self.tasks.read().await;
            let entry = guard
                .get(id)
                .ok_or_else(|| CoreError::TaskNotFound(id.into()))?;
            if entry.worker_active {
                let _ = entry.control_tx.send(ControlSignal::Cancel);
                Some(Arc::clone(&entry.settled_notify))
            } else {
                None
            }
        };
        if let Some(notify) = prev_notify {
            let _ = tokio::time::timeout(Duration::from_millis(800), notify.notified()).await;
        }
        Ok(())
    }

    pub async fn resume(self: &Arc<Self>, id: &str) -> Result<()> {
        {
            let guard = self.tasks.read().await;
            let entry = guard
                .get(id)
                .ok_or_else(|| CoreError::TaskNotFound(id.into()))?;
            if entry.snapshot.status == DownloadStatus::Completed
                || (matches!(
                    entry.snapshot.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                ) && entry.worker_active)
            {
                return Ok(());
            }
        }
        self.wait_previous_worker_settled(id).await?;
        let next_gen = {
            let mut guard = self.tasks.write().await;
            let entry = guard
                .get_mut(id)
                .ok_or_else(|| CoreError::TaskNotFound(id.into()))?;
            if entry.snapshot.status == DownloadStatus::Completed {
                return Ok(());
            }
            let (tx, _) = watch::channel(ControlSignal::Run);
            entry.control_tx = tx;
            entry.request.start_immediately = true;
            entry.request.scheduled_start_epoch = None;
            entry.snapshot.scheduled_start_epoch = None;
            entry.snapshot.status = DownloadStatus::Probing;
            entry.snapshot.error_message = None;
            entry.worker_active = true;
            entry.worker_gen = entry.worker_gen.wrapping_add(1);
            let _ = self.events_tx.send(entry.snapshot.clone());
            entry.worker_gen
        };
        self.spawn_worker(id.to_string(), next_gen);
        Ok(())
    }

    /// Replaces an expired URL + optional fresh cookies/headers while keeping all downloaded bytes.
    pub async fn refresh_link(
        self: &Arc<Self>,
        id: &str,
        new_url: String,
        new_headers: Option<HashMap<String, String>>,
    ) -> Result<()> {
        self.wait_previous_worker_settled(id).await?;
        let next_gen = {
            let mut guard = self.tasks.write().await;
            let entry = guard
                .get_mut(id)
                .ok_or_else(|| CoreError::TaskNotFound(id.into()))?;
            entry.request.url = new_url.clone();
            if let Some(h) = new_headers {
                entry.request.headers = h;
            }
            entry.snapshot.url = new_url;
            entry.snapshot.error_message = None;
            entry.snapshot.status = DownloadStatus::Probing;
            let (tx, _) = watch::channel(ControlSignal::Run);
            entry.control_tx = tx;
            entry.worker_active = true;
            entry.worker_gen = entry.worker_gen.wrapping_add(1);
            let _ = self.events_tx.send(entry.snapshot.clone());
            entry.worker_gen
        };
        self.spawn_worker(id.to_string(), next_gen);
        Ok(())
    }

    /// Removes the task entry from state (without deleting files from disk).
    pub async fn remove(self: &Arc<Self>, id: &str) -> Result<()> {
        self.remove_with_options(id, false).await
    }

    /// Removes the task entry and, when `delete_from_disk` is true, permanently removes both
    /// `.pdpart` staging files and completed final files from the filesystem / File Explorer.
    pub async fn remove_with_options(
        self: &Arc<Self>,
        id: &str,
        delete_from_disk: bool,
    ) -> Result<()> {
        let removed_info = {
            let mut guard = self.tasks.write().await;
            if let Some(entry) = guard.remove(id) {
                let _ = entry.control_tx.send(ControlSignal::Cancel);
                Some((
                    PathBuf::from(entry.snapshot.final_path),
                    PathBuf::from(entry.snapshot.staging_path),
                    entry.worker_active,
                    Arc::clone(&entry.settled_notify),
                ))
            } else {
                None
            }
        };

        if let Some((final_path, part_path, was_active, notify)) = removed_info {
            if was_active {
                let _ = tokio::time::timeout(Duration::from_secs(2), notify.notified()).await;
            }
            {
                let store = self.store.lock().await;
                store.delete_task(id)?;
            }
            if delete_from_disk {
                if part_path != final_path {
                    remove_file_with_retry(&part_path).await?;
                }
                remove_file_with_retry(&final_path).await?;
            }
        } else {
            let store = self.store.lock().await;
            store.delete_task(id)?;
        }

        self.promote_queued().await;
        Ok(())
    }

    /// Runs a task to completion and returns its final snapshot (handy for CLI & tests).
    pub async fn wait_until_settled(&self, id: &str) -> Result<DownloadSnapshot> {
        let mut rx = self.subscribe();
        loop {
            if let Some(snap) = self.get_snapshot(id).await {
                if !matches!(
                    snap.status,
                    DownloadStatus::Probing | DownloadStatus::Downloading | DownloadStatus::Queued
                ) {
                    return Ok(snap);
                }
            } else {
                return Err(CoreError::TaskNotFound(id.into()));
            }
            let _ = tokio::time::timeout(Duration::from_millis(200), rx.recv()).await;
        }
    }

    fn spawn_worker(self: &Arc<Self>, id: String, worker_gen: u64) {
        let engine = Arc::clone(self);
        tokio::spawn(async move {
            let _guard = {
                let guard = engine.tasks.read().await;
                guard
                    .get(&id)
                    .map(|e| FinishGuard(Arc::clone(&e.settled_notify)))
            };
            if let Err(err) = engine.execute_download(&id, worker_gen).await {
                engine.handle_task_error(&id, worker_gen, err).await;
            }
            {
                let mut guard = engine.tasks.write().await;
                if let Some(entry) = guard.get_mut(&id) {
                    if entry.worker_gen == worker_gen {
                        entry.worker_active = false;
                    }
                }
            }
            drop(_guard);
            engine.promote_queued().await;
        });
    }

    async fn handle_task_error(&self, id: &str, worker_gen: u64, err: CoreError) {
        let (status, msg) = match &err {
            CoreError::UrlExpired { .. } => (DownloadStatus::Expired, err.to_string()),
            CoreError::HtmlBlockPage { .. } => (DownloadStatus::BlockedHtml, err.to_string()),
            CoreError::Cancelled => (DownloadStatus::Paused, "Paused".into()),
            _ => (DownloadStatus::Error, err.to_string()),
        };

        let persisted = {
            let mut guard = self.tasks.write().await;
            let Some(entry) = guard.get_mut(id) else {
                return;
            };
            if entry.worker_gen != worker_gen {
                return;
            }
            entry.worker_active = false;
            if matches!(err, CoreError::Cancelled)
                && entry.snapshot.status == DownloadStatus::Paused
            {
                entry.snapshot.speed_bps = 0;
                entry.snapshot.eta_secs = None;
            } else {
                entry.snapshot.status = status;
                entry.snapshot.speed_bps = 0;
                entry.snapshot.eta_secs = None;
                entry.snapshot.connections_active = 0;
                if !matches!(err, CoreError::Cancelled) {
                    entry.snapshot.error_message = Some(msg);
                }
            }
            let _ = self.events_tx.send(entry.snapshot.clone());
            self.to_persisted(entry)
        };

        let store = self.store.lock().await;
        let _ = store.upsert_task(&persisted);
    }

    fn to_persisted(&self, entry: &TaskEntry) -> PersistedTask {
        let st = match entry.snapshot.status {
            DownloadStatus::Downloading | DownloadStatus::Probing => PersistedStatus::Downloading,
            DownloadStatus::Paused => PersistedStatus::Paused,
            DownloadStatus::Queued => PersistedStatus::Queued,
            DownloadStatus::Expired => PersistedStatus::Expired,
            DownloadStatus::BlockedHtml => PersistedStatus::BlockedHtml,
            DownloadStatus::Error => PersistedStatus::Error,
            DownloadStatus::Completed => PersistedStatus::Completed,
        };
        PersistedTask {
            id: entry.snapshot.id.clone(),
            url: entry.snapshot.url.clone(),
            origin_page_url: entry.snapshot.origin_page_url.clone(),
            final_path: entry.snapshot.final_path.clone(),
            part_path: entry.snapshot.staging_path.clone(),
            total_bytes: entry.snapshot.total_bytes,
            etag: entry.snapshot.etag.clone(),
            last_modified: entry.last_modified.clone(),
            status: st,
            intervals: entry.intervals.clone(),
            sha256: entry.snapshot.sha256.clone(),
            error_message: entry.snapshot.error_message.clone(),
            updated_at_epoch: epoch_now(),
        }
    }

    async fn execute_download(self: &Arc<Self>, id: &str, worker_gen: u64) -> Result<()> {
        let started_at = Instant::now();
        let (mut req, prev_total, prev_etag, prev_last_mod, prev_final, prev_part, mut intervals, mut control_rx) = {
            let guard = self.tasks.read().await;
            let entry = guard
                .get(id)
                .ok_or_else(|| CoreError::TaskNotFound(id.into()))?;
            (
                entry.request.clone(),
                entry.snapshot.total_bytes,
                entry.snapshot.etag.clone(),
                entry.last_modified.clone(),
                PathBuf::from(&entry.snapshot.final_path),
                PathBuf::from(&entry.snapshot.staging_path),
                entry.intervals.clone(),
                entry.control_tx.subscribe(),
            )
        };

        let tuning = self.tuning.read().await.clone();
        let profile = BrowserProfile::from_label(&req.tls_profile);
        let client = self.get_client(profile, &tuning).await?;

        // Probe with clean retry on transient network drops, interruptible by Pause/Cancel.
        let info = {
            let mut attempt = 0u32;
            loop {
                if *control_rx.borrow() != ControlSignal::Run {
                    return Err(CoreError::Cancelled);
                }
                let probe_res = tokio::select! {
                    _ = control_rx.changed() => {
                        if *control_rx.borrow() != ControlSignal::Run {
                            return Err(CoreError::Cancelled);
                        }
                        continue;
                    }
                    res = probe_url(&client, &req.url, &req.headers, req.filename.as_deref()) => res,
                };
                match probe_res {
                    Ok(i) => break i,
                    Err(e)
                        if attempt < 2
                            && !matches!(
                                e,
                                CoreError::UrlExpired { .. } | CoreError::HtmlBlockPage { .. }
                            ) =>
                    {
                        attempt += 1;
                        let delay = Duration::from_secs(tuning.retry_delay_secs.min(5));
                        tokio::select! {
                            _ = control_rx.changed() => {
                                if *control_rx.borrow() != ControlSignal::Run {
                                    return Err(CoreError::Cancelled);
                                }
                            }
                            _ = tokio::time::sleep(delay) => {}
                        }
                    }
                    Err(e) => return Err(e),
                }
            }
        };

        if info.stripped_referer {
            req.headers
                .retain(|k, _| !k.eq_ignore_ascii_case("referer") && !k.eq_ignore_ascii_case("origin"));
        }

        let is_resuming = prev_total > 0 && intervals.total_downloaded() > 0;
        if is_resuming {
            validate_resume_metadata(
                prev_total,
                prev_etag.as_deref(),
                prev_last_mod.as_deref(),
                info.total_bytes,
                info.etag.as_deref(),
                info.last_modified.as_deref(),
            )?;
        }

        let final_path = if is_resuming {
            prev_final
        } else {
            let safe_probe_name = crate::guard::sanitize_filename(&info.filename);
            let resolved_dir = if req.auto_categorize {
                self.app_settings
                    .read()
                    .await
                    .resolve_save_dir_for(&safe_probe_name)
            } else {
                req.save_dir.clone()
            };
            let candidate = resolved_dir.join(&safe_probe_name);
            match resolve_conflict_path(&candidate, tuning.conflict_policy) {
                Some(p) => p,
                None => {
                    return Err(CoreError::Transport(format!(
                        "File '{}' already exists (Skip policy enabled)",
                        candidate.display()
                    )));
                }
            }
        };
        let resolved_name = final_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&info.filename)
            .to_string();

        let part_path = if is_resuming && prev_part.exists() {
            prev_part
        } else {
            self.compute_part_path(id, &final_path, tuning.temp_staging_dir.as_deref())
        };
        let total_bytes = info.total_bytes.unwrap_or(0);

        if total_bytes > 0 && !intervals.is_complete(total_bytes) {
            if let Some(first_range) = intervals.ranges().first() {
                if prev_etag.is_none()
                    && prev_last_mod.is_none()
                    && first_range.len() >= 4096
                    && part_path.exists()
                {
                    self.verify_overlap_4kb(&client, &info.final_url, &req.headers, &part_path)
                        .await?;
                }
            }
        }

        if *control_rx.borrow() != ControlSignal::Run {
            return Err(CoreError::Cancelled);
        }
        let persisted_meta = {
            let mut guard = self.tasks.write().await;
            if let Some(entry) = guard.get_mut(id) {
                if entry.worker_gen != worker_gen || entry.snapshot.status == DownloadStatus::Paused {
                    return Err(CoreError::Cancelled);
                }
                entry.snapshot.filename = resolved_name.clone();
                entry.snapshot.url = info.final_url.clone();
                entry.snapshot.final_path = final_path.to_string_lossy().into_owned();
                entry.snapshot.staging_path = part_path.to_string_lossy().into_owned();
                entry.snapshot.total_bytes = total_bytes;
                entry.snapshot.range_supported = info.accept_ranges;
                entry.snapshot.etag = info.etag.clone();
                entry.snapshot.status = DownloadStatus::Downloading;
                entry.last_modified = info.last_modified.clone();
                let _ = self.events_tx.send(entry.snapshot.clone());
                Some(self.to_persisted(entry))
            } else {
                None
            }
        };
        if let Some(p) = persisted_meta {
            let store = self.store.lock().await;
            let _ = store.upsert_task(&p);
        }

        if total_bytes == 0 || !info.accept_ranges {
            return self
                .download_single_stream(
                    id,
                    worker_gen,
                    &client,
                    &info.final_url,
                    total_bytes,
                    &req,
                    &tuning,
                    &part_path,
                    &final_path,
                    started_at,
                    &mut control_rx,
                )
                .await;
        }

        let missing = intervals.missing_ranges(total_bytes);
        let staging = Arc::new(SparseStagingFile::open_or_create(&part_path, Some(total_bytes))?);

        if !missing.is_empty() {
            let max_conns = req.connections.clamp(1, 32);
            let min_split = tuning.min_split_bytes;
            let worker_count = if total_bytes < min_split * 2 {
                1
            } else {
                max_conns.min((total_bytes / min_split).max(1) as usize)
            };

            let worker_clients = self
                .get_worker_clients(profile, &tuning, worker_count)
                .await?;
            let shared_headers = Arc::new(to_header_map(&req.headers));
            let slices = partition_missing(&missing, worker_count);
            let queue = Arc::new(Mutex::new(slices));
            let (tx, mut rx) = mpsc::channel::<WritePacket>(2048);
            let aborted_flag = Arc::new(AtomicBool::new(false));
            let guard_error: Arc<Mutex<Option<CoreError>>> = Arc::new(Mutex::new(None));

            // Dedicated blocking OS writer thread so disk writes never stall async network workers.
            let staging_writer = Arc::clone(&staging);
            let ram_cache_bytes = tuning.ram_cache_bytes;
            let segment_flush_bytes = tuning.segment_flush_bytes;
            let mut disk_intervals = intervals.clone();
            let flushed_total_atomic = Arc::new(AtomicU64::new(disk_intervals.total_downloaded()));
            let flushed_for_writer = Arc::clone(&flushed_total_atomic);
            let writer_handle = tokio::task::spawn_blocking(move || {
                let mut coalescer = WriteCoalescer::new(ram_cache_bytes, segment_flush_bytes);
                while let Some(first) = rx.blocking_recv() {
                    let flushed = coalescer.push(first.offset, first.data, &staging_writer)?;
                    for r in flushed {
                        disk_intervals.add_range(r.start, r.end);
                    }
                    for _ in 0..63 {
                        match rx.try_recv() {
                            Ok(pkt) => {
                                let flushed =
                                    coalescer.push(pkt.offset, pkt.data, &staging_writer)?;
                                for r in flushed {
                                    disk_intervals.add_range(r.start, r.end);
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    flushed_for_writer.store(disk_intervals.total_downloaded(), Ordering::Relaxed);
                }
                let tail = coalescer.flush_all(&staging_writer)?;
                for r in tail {
                    disk_intervals.add_range(r.start, r.end);
                }
                flushed_for_writer.store(disk_intervals.total_downloaded(), Ordering::Relaxed);
                Ok::<ByteIntervalSet, CoreError>(disk_intervals)
            });

            // Unified 250ms smooth rolling speed ticker decoupled from blocking disk I/O
            let (ticker_stop_tx, mut ticker_stop_rx) = tokio::sync::oneshot::channel::<()>();
            let ticker_engine = Arc::clone(self);
            let ticker_id = id.to_string();
            let ticker_queue = Arc::clone(&queue);
            let ticker_flushed = Arc::clone(&flushed_total_atomic);
            let live_received_atomic =
                Arc::new(AtomicU64::new(intervals.total_downloaded()));
            let ticker_received = Arc::clone(&live_received_atomic);
            let ticker_smoothing = tuning.speed_smoothing_buckets;
            let ticker_handle = tokio::spawn(async move {
                let mut meter = RollingSpeedMeter::new(ticker_smoothing);
                let mut tick_timer = tokio::time::interval(Duration::from_millis(250));
                tick_timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                let mut last_tick = Instant::now();
                loop {
                    tokio::select! {
                        biased;
                        _ = &mut ticker_stop_rx => break,
                        _ = tick_timer.tick() => {
                            let dt = last_tick.elapsed().as_secs_f64().max(0.05);
                            last_tick = Instant::now();
                            ticker_engine
                                .publish_progress_tick(
                                    &ticker_id,
                                    worker_gen,
                                    ticker_flushed
                                        .load(Ordering::Relaxed)
                                        .max(ticker_received.load(Ordering::Relaxed)),
                                    &ticker_queue,
                                    &mut meter,
                                    dt,
                                    started_at.elapsed().as_secs(),
                                )
                                .await;
                        }
                    }
                }
            });

            // Spawn resilient HTTP workers with dedicated TCP connections & tail work-stealing
            let mut aimd = AimdController::new(1, max_conns, worker_count);
            let mut workers = Vec::with_capacity(worker_count);
            let dynamic_steal = tuning.dynamic_segmentation;
            let max_retries = tuning.max_retries;
            let base_retry_delay = tuning.retry_delay_secs;
            let html_guard = tuning.html_block_page_guard;

            for (worker_id, c) in worker_clients.into_iter().enumerate() {
                let u = info.final_url.clone();
                let hdrs = Arc::clone(&shared_headers);
                let fname = resolved_name.clone();
                let q = Arc::clone(&queue);
                let tx_w = tx.clone();
                let lim = Arc::clone(&self.limiter);
                let received_tot = Arc::clone(&live_received_atomic);
                let mut ctrl = control_rx.clone();
                let abort = Arc::clone(&aborted_flag);
                let err_slot = Arc::clone(&guard_error);

                workers.push(tokio::spawn(async move {
                    let mut retries_used = 0u32;

                    loop {
                        if abort.load(Ordering::Relaxed)
                            || *ctrl.borrow() != ControlSignal::Run
                        {
                            break;
                        }

                        let acquired = acquire_work(
                            worker_id,
                            &q,
                            min_split,
                            dynamic_steal,
                        )
                        .await;
                        let Some(atomics) = acquired else {
                            break;
                        };

                        let mut cur_offset = atomics.next_offset.load(Ordering::Acquire);
                        let cur_end = atomics.end.load(Ordering::Acquire);
                        if cur_offset >= cur_end {
                            atomics.state.store(SegmentState::Done.to_u8(), Ordering::Release);
                            continue;
                        }

                        let resp_res = tokio::select! {
                            biased;
                            _ = ctrl.changed() => {
                                if *ctrl.borrow() != ControlSignal::Run {
                                    break;
                                }
                                continue;
                            }
                            res = c
                                .get(&u)
                                .headers((*hdrs).clone())
                                .header(RANGE, format!("bytes={cur_offset}-{}", cur_end - 1))
                                .send() => res,
                        };

                        let resp = match resp_res {
                            Ok(r) => r,
                            Err(e) => {
                                if retries_used < max_retries && *ctrl.borrow() == ControlSignal::Run {
                                    retries_used += 1;
                                    let wait = retry_backoff(base_retry_delay, retries_used, None);
                                    if wait_interruptible(&mut ctrl, wait).await {
                                        continue;
                                    }
                                    break;
                                }
                                atomics.state.store(SegmentState::Error.to_u8(), Ordering::Release);
                                set_error_once(&err_slot, &abort, CoreError::Transport(e.to_string())).await;
                                break;
                            }
                        };

                        let status = resp.status().as_u16();
                        if status == 401 || status == 403 {
                            atomics.state.store(SegmentState::Error.to_u8(), Ordering::Release);
                            set_error_once(&err_slot, &abort, CoreError::UrlExpired { status }).await;
                            break;
                        }
                        if status == 429 || status == 503 || status >= 500 || status == 408 {
                            let retry_after = resp
                                .headers()
                                .get(RETRY_AFTER)
                                .and_then(|v| v.to_str().ok())
                                .and_then(|s| s.parse::<u64>().ok());
                            if retries_used < max_retries && *ctrl.borrow() == ControlSignal::Run {
                                retries_used += 1;
                                let wait = retry_backoff(base_retry_delay, retries_used, retry_after);
                                if wait_interruptible(&mut ctrl, wait).await {
                                    continue;
                                }
                                break;
                            }
                            atomics.state.store(SegmentState::Error.to_u8(), Ordering::Release);
                            let err = if status == 429 || status == 503 {
                                CoreError::RateLimited {
                                    status,
                                    retry_after_secs: retry_after.or(Some(1)),
                                }
                            } else {
                                CoreError::Transport(format!("HTTP {status} during range fetch"))
                            };
                            set_error_once(&err_slot, &abort, err).await;
                            break;
                        }
                        if !resp.status().is_success() {
                            atomics.state.store(SegmentState::Error.to_u8(), Ordering::Release);
                            set_error_once(
                                &err_slot,
                                &abort,
                                CoreError::Transport(format!("HTTP {status} during range fetch")),
                            )
                            .await;
                            break;
                        }

                        let ct = resp
                            .headers()
                            .get(CONTENT_TYPE)
                            .and_then(|v| v.to_str().ok())
                            .map(str::to_string);
                        let cd = resp
                            .headers()
                            .get(CONTENT_DISPOSITION)
                            .and_then(|v| v.to_str().ok())
                            .map(str::to_string);

                        let mut checked_magic = cur_offset != 0 || !html_guard;
                        let mut stream = resp.bytes_stream();
                        let mut stream_err: Option<CoreError> = None;

                        loop {
                            let next_item = tokio::select! {
                                biased;
                                _ = ctrl.changed() => {
                                    if *ctrl.borrow() != ControlSignal::Run {
                                        break;
                                    }
                                    continue;
                                }
                                item = stream.next() => item,
                            };

                            let Some(chunk_res) = next_item else { break };
                            let chunk = match chunk_res {
                                Ok(b) => b,
                                Err(e) => {
                                    stream_err = Some(CoreError::Transport(e.to_string()));
                                    break;
                                }
                            };
                            if chunk.is_empty() {
                                continue;
                            }

                            if !checked_magic {
                                checked_magic = true;
                                if let Some(reason) = detect_html_block_page(
                                    ct.as_deref(),
                                    cd.as_deref(),
                                    &chunk,
                                    &fname,
                                ) {
                                    atomics.state.store(SegmentState::Error.to_u8(), Ordering::Release);
                                    set_error_once(
                                        &err_slot,
                                        &abort,
                                        CoreError::HtmlBlockPage { reason },
                                    )
                                    .await;
                                    break;
                                }
                            }

                            let allowed_end = atomics.end.load(Ordering::Acquire);
                            if cur_offset >= allowed_end {
                                break;
                            }
                            let take = (allowed_end - cur_offset).min(chunk.len() as u64) as usize;
                            let payload = if take < chunk.len() {
                                chunk.slice(..take)
                            } else {
                                chunk
                            };

                            lim.acquire(payload.len()).await;

                            let plen = payload.len() as u64;
                            let write_offset = cur_offset;
                            cur_offset += plen;
                            atomics.window_bytes.fetch_add(plen, Ordering::Relaxed);
                            atomics.next_offset.store(cur_offset, Ordering::Release);
                            received_tot.fetch_add(plen, Ordering::Relaxed);
                            retries_used = 0;

                            if tx_w
                                .send(WritePacket {
                                    offset: write_offset,
                                    data: payload,
                                })
                                .await
                                .is_err()
                            {
                                break;
                            }

                            if cur_offset >= allowed_end {
                                atomics.state.store(SegmentState::Done.to_u8(), Ordering::Release);
                                break;
                            }
                        }

                        if let Some(err) = stream_err {
                            if retries_used < max_retries && *ctrl.borrow() == ControlSignal::Run {
                                retries_used += 1;
                                let wait = retry_backoff(base_retry_delay, retries_used, None);
                                if wait_interruptible(&mut ctrl, wait).await {
                                    continue;
                                }
                                break;
                            }
                            atomics.state.store(SegmentState::Error.to_u8(), Ordering::Release);
                            set_error_once(&err_slot, &abort, err).await;
                            break;
                        }

                        if abort.load(Ordering::Relaxed)
                            || *ctrl.borrow() != ControlSignal::Run
                        {
                            break;
                        }
                    }
                }));
            }

            drop(tx);
            for w in workers {
                let _ = w.await;
            }

            let writer_res = writer_handle.await;
            let _ = ticker_stop_tx.send(());
            let _ = ticker_handle.await;
            let updated_intervals = writer_res
                .map_err(|e| CoreError::Transport(e.to_string()))??;

            if let Some(err) = guard_error.lock().await.take() {
                if matches!(err, CoreError::RateLimited { .. }) {
                    aimd.on_congestion_or_429();
                }
                self.save_intervals(id, worker_gen, &updated_intervals).await;
                return Err(err);
            }

            if *control_rx.borrow() != ControlSignal::Run {
                self.save_intervals(id, worker_gen, &updated_intervals).await;
                return Err(CoreError::Cancelled);
            }

            if !updated_intervals.is_complete(total_bytes) {
                self.save_intervals(id, worker_gen, &updated_intervals).await;
                return Err(CoreError::Transport(
                    "incomplete byte range after workers finished".into(),
                ));
            }
            intervals = updated_intervals;
        }

        let staging_owned = Arc::try_unwrap(staging)
            .map_err(|_| CoreError::Transport("staging handle still shared".into()))?;
        let final_path_owned = final_path.clone();
        let expected_sha = req.expected_sha256.clone();
        let auto_sha = tuning.auto_verify_sha256;
        let actual_sha = tokio::task::spawn_blocking(move || -> Result<String> {
            staging_owned.finalize_atomic(&final_path_owned)?;
            if let Some(expected) = &expected_sha {
                verify_sha256(&final_path_owned, expected).map_err(Into::into)
            } else if auto_sha {
                sha256_file(&final_path_owned).map_err(Into::into)
            } else {
                Ok(String::new())
            }
        })
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))??;

        let final_sha = if actual_sha.is_empty() {
            "Not computed (auto SHA-256 disabled)".into()
        } else {
            actual_sha
        };

        self.mark_completed(
            id,
            worker_gen,
            total_bytes,
            intervals,
            final_sha,
            started_at.elapsed().as_secs(),
        )
        .await;
        Ok(())
    }

    async fn verify_overlap_4kb(
        &self,
        client: &Client,
        url: &str,
        headers: &HashMap<String, String>,
        part_path: &Path,
    ) -> Result<()> {
        let resp = client
            .get(url)
            .headers(to_header_map(headers))
            .header(RANGE, "bytes=0-4095")
            .send()
            .await
            .map_err(|e| CoreError::Transport(e.to_string()))?;
        let remote_head = resp
            .bytes()
            .await
            .map_err(|e| CoreError::Transport(e.to_string()))?;
        if remote_head.len() < 4096 {
            return Ok(());
        }
        let file = SparseStagingFile::open_or_create(part_path, None)?;
        let mut local_head = vec![0u8; 4096];
        file.read_exact_at(0, &mut local_head)?;
        if local_head != remote_head[..4096] {
            return Err(CoreError::Storage(
                pd_storage::StorageError::FileChangedOnResume {
                    reason: "4 KB overlap bytes differ from remote source".into(),
                },
            ));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_single_stream(
        self: &Arc<Self>,
        id: &str,
        worker_gen: u64,
        client: &Client,
        url: &str,
        total_hint: u64,
        req: &DownloadRequest,
        tuning: &RuntimeTuning,
        part_path: &Path,
        final_path: &Path,
        started_at: Instant,
        control_rx: &mut watch::Receiver<ControlSignal>,
    ) -> Result<()> {
        let headers_map = to_header_map(&req.headers);
        let resp = tokio::select! {
            biased;
            _ = control_rx.changed() => {
                if *control_rx.borrow() != ControlSignal::Run {
                    return Err(CoreError::Cancelled);
                }
                client
                    .get(url)
                    .headers(headers_map)
                    .send()
                    .await
                    .map_err(|e| CoreError::Transport(e.to_string()))?
            }
            res = client
                .get(url)
                .headers(headers_map.clone())
                .send() => res.map_err(|e| CoreError::Transport(e.to_string()))?,
        };
        let status = resp.status().as_u16();
        if status == 401 || status == 403 {
            return Err(CoreError::UrlExpired { status });
        }
        if !resp.status().is_success() {
            return Err(CoreError::Transport(format!("HTTP {status} on fallback GET")));
        }

        let ct = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let cd = resp
            .headers()
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let fname = final_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download.bin")
            .to_string();

        let staging = SparseStagingFile::open_or_create(part_path, None)?;
        let mut coalescer =
            WriteCoalescer::new(tuning.ram_cache_bytes, tuning.segment_flush_bytes);
        let mut stream = resp.bytes_stream();
        let mut offset = 0u64;
        let mut checked = !tuning.html_block_page_guard;
        let mut meter = RollingSpeedMeter::new(tuning.speed_smoothing_buckets);
        let mut window_bytes = 0u64;
        let mut hasher = (req.expected_sha256.is_some() || tuning.auto_verify_sha256)
            .then(Sha256::new);
        let mut tick = tokio::time::interval(Duration::from_millis(250));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut last_tick = Instant::now();

        loop {
            tokio::select! {
                biased;
                _ = control_rx.changed() => {
                    if *control_rx.borrow() != ControlSignal::Run {
                        return Err(CoreError::Cancelled);
                    }
                }
                _ = tick.tick() => {
                    let dt = last_tick.elapsed().as_secs_f64().max(0.05);
                    last_tick = Instant::now();
                    let bytes = window_bytes;
                    window_bytes = 0;
                    let bps = meter.record_tick(bytes, dt);
                    self.publish_single_stream_progress(
                        id,
                        worker_gen,
                        offset,
                        total_hint,
                        bps,
                        started_at.elapsed().as_secs(),
                    )
                    .await;
                }
                item = stream.next() => {
                    let Some(chunk_res) = item else { break };
                    let chunk = chunk_res.map_err(|e| CoreError::Transport(e.to_string()))?;
                    if chunk.is_empty() {
                        continue;
                    }
                    if !checked {
                        checked = true;
                        if let Some(reason) =
                            detect_html_block_page(ct.as_deref(), cd.as_deref(), &chunk, &fname)
                        {
                            return Err(CoreError::HtmlBlockPage { reason });
                        }
                    }
                    self.limiter.acquire(chunk.len()).await;
                    if let Some(h) = &mut hasher {
                        h.update(&chunk);
                    }
                    let len = chunk.len() as u64;
                    let _ = coalescer.push(offset, chunk, &staging)?;
                    offset += len;
                    window_bytes += len;
                }
            }
        }

        let _ = coalescer.flush_all(&staging)?;
        let final_path_owned = final_path.to_path_buf();
        tokio::task::spawn_blocking(move || staging.finalize_atomic(&final_path_owned))
            .await
            .map_err(|e| CoreError::Transport(e.to_string()))??;

        let actual_sha = if let Some(h) = hasher {
            let computed = encode_hex(&h.finalize());
            if let Some(expected) = &req.expected_sha256 {
                if !computed.eq_ignore_ascii_case(expected.trim()) {
                    return Err(CoreError::Storage(
                        pd_storage::StorageError::ChecksumMismatch {
                            expected: expected.trim().to_ascii_lowercase(),
                            actual: computed,
                        },
                    ));
                }
            }
            computed
        } else {
            String::new()
        };
        let final_sha = if actual_sha.is_empty() {
            "Not computed (auto SHA-256 disabled)".into()
        } else {
            actual_sha
        };
        let mut intervals = ByteIntervalSet::new();
        intervals.add_range(0, offset);
        self.mark_completed(
            id,
            worker_gen,
            offset,
            intervals,
            final_sha,
            started_at.elapsed().as_secs(),
        )
        .await;
        Ok(())
    }

    async fn publish_single_stream_progress(
        &self,
        id: &str,
        worker_gen: u64,
        downloaded: u64,
        total_hint: u64,
        speed_bps: u64,
        elapsed_secs: u64,
    ) {
        let mut guard = self.tasks.write().await;
        if let Some(entry) = guard.get_mut(id) {
            if entry.worker_gen != worker_gen
                || !matches!(
                    entry.snapshot.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                )
            {
                return;
            }
            let total = entry.snapshot.total_bytes.max(total_hint);
            entry.snapshot.total_bytes = total;
            entry.snapshot.downloaded_bytes = downloaded;
            entry.snapshot.speed_bps = speed_bps;
            entry.snapshot.elapsed_secs = elapsed_secs;
            entry.snapshot.eta_secs = if total > 0 {
                eta_seconds(total.saturating_sub(downloaded), speed_bps)
            } else {
                None
            };
            entry.snapshot.connections_active = 1;
            entry.snapshot.segments = vec![SegmentSnapshot {
                id: 1,
                start_byte: 0,
                end_byte: total.max(downloaded),
                downloaded_bytes: downloaded,
                speed_bps,
                state: SegmentState::Active,
            }];
            let _ = self.events_tx.send(entry.snapshot.clone());
        }
    }

    async fn publish_progress_tick(
        &self,
        id: &str,
        worker_gen: u64,
        disk_written: u64,
        queue: &Arc<Mutex<Vec<WorkerSlice>>>,
        meter: &mut RollingSpeedMeter,
        dt_secs: f64,
        elapsed_secs: u64,
    ) {
        let mut tick_bytes_total = 0u64;
        let segments: Vec<SegmentSnapshot> = {
            let mut q = queue.lock().await;
            let mut out = Vec::with_capacity(q.len());
            for s in q.iter_mut() {
                let start = s.atomics.start.load(Ordering::Relaxed);
                let next = s.atomics.next_offset.load(Ordering::Relaxed);
                let end = s.atomics.end.load(Ordering::Relaxed);
                let delta = s.atomics.window_bytes.swap(0, Ordering::Relaxed);
                let state = SegmentState::from_u8(s.atomics.state.load(Ordering::Relaxed));
                tick_bytes_total += delta;

                if matches!(state, SegmentState::Active | SegmentState::Stealing) || delta > 0 {
                    let sample = delta as f64 / dt_secs;
                    let smooth_seg = s.ewma.record(sample).round() as u64;
                    s.atomics.speed_bps.store(smooth_seg, Ordering::Relaxed);
                } else {
                    s.atomics.speed_bps.store(0, Ordering::Relaxed);
                }

                out.push(SegmentSnapshot {
                    id: s.id + 1,
                    start_byte: start,
                    end_byte: end,
                    downloaded_bytes: next.saturating_sub(start),
                    speed_bps: s.atomics.speed_bps.load(Ordering::Relaxed),
                    state,
                });
            }
            out
        };

        let smoothed_total = meter.record_tick(tick_bytes_total, dt_secs);
        let active_conns = segments
            .iter()
            .filter(|s| matches!(s.state, SegmentState::Active | SegmentState::Stealing))
            .count();

        let mut guard = self.tasks.write().await;
        if let Some(entry) = guard.get_mut(id) {
            if entry.worker_gen != worker_gen
                || !matches!(
                    entry.snapshot.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                )
            {
                return;
            }
            let live_written: u64 = segments.iter().map(|s| s.downloaded_bytes).sum();
            let total = entry.snapshot.total_bytes;
            let downloaded = live_written
                .max(disk_written)
                .max(entry.snapshot.downloaded_bytes)
                .min(if total > 0 { total } else { u64::MAX });
            entry.snapshot.downloaded_bytes = downloaded;
            entry.snapshot.speed_bps = smoothed_total;
            entry.snapshot.elapsed_secs = elapsed_secs;
            entry.snapshot.eta_secs = if total > 0 {
                eta_seconds(total.saturating_sub(downloaded), smoothed_total)
            } else {
                None
            };
            entry.snapshot.connections_active = active_conns;
            entry.snapshot.segments = segments;
            let _ = self.events_tx.send(entry.snapshot.clone());
        }
    }

    async fn save_intervals(&self, id: &str, worker_gen: u64, intervals: &ByteIntervalSet) {
        let persisted = {
            let mut guard = self.tasks.write().await;
            let Some(entry) = guard.get_mut(id) else {
                return;
            };
            if entry.worker_gen != worker_gen {
                return;
            }
            entry.intervals = intervals.clone();
            entry.snapshot.downloaded_bytes = intervals.total_downloaded();
            self.to_persisted(entry)
        };
        let store = self.store.lock().await;
        let _ = store.upsert_task(&persisted);
    }

    async fn mark_completed(
        &self,
        id: &str,
        worker_gen: u64,
        total_bytes: u64,
        intervals: ByteIntervalSet,
        sha256: String,
        elapsed_secs: u64,
    ) {
        let persisted = {
            let mut guard = self.tasks.write().await;
            let Some(entry) = guard.get_mut(id) else {
                return;
            };
            if entry.worker_gen != worker_gen {
                return;
            }
            entry.worker_active = false;
            entry.intervals = intervals;
            entry.snapshot.total_bytes = total_bytes;
            entry.snapshot.downloaded_bytes = total_bytes;
            entry.snapshot.speed_bps = 0;
            entry.snapshot.eta_secs = Some(0);
            entry.snapshot.elapsed_secs = elapsed_secs;
            entry.snapshot.connections_active = 0;
            entry.snapshot.status = DownloadStatus::Completed;
            entry.snapshot.sha256 = Some(sha256);
            entry.snapshot.staging_path = entry.snapshot.final_path.clone();
            for s in &mut entry.snapshot.segments {
                s.state = SegmentState::Done;
                s.downloaded_bytes = s.end_byte.saturating_sub(s.start_byte);
                s.speed_bps = 0;
            }
            let _ = self.events_tx.send(entry.snapshot.clone());
            self.to_persisted(entry)
        };
        let store = self.store.lock().await;
        let _ = store.upsert_task(&persisted);
    }
}

fn retry_backoff(base_secs: u64, attempt: u32, retry_after_secs: Option<u64>) -> Duration {
    if let Some(ra) = retry_after_secs {
        return Duration::from_secs(ra.clamp(1, 30));
    }
    let exp = base_secs.saturating_mul(1u64 << (attempt.saturating_sub(1)).min(3));
    Duration::from_secs(exp.clamp(1, 20))
}

async fn wait_interruptible(ctrl: &mut watch::Receiver<ControlSignal>, dur: Duration) -> bool {
    tokio::select! {
        _ = ctrl.changed() => *ctrl.borrow() == ControlSignal::Run,
        _ = tokio::time::sleep(dur) => *ctrl.borrow() == ControlSignal::Run,
    }
}

async fn remove_file_with_retry(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    for attempt in 0..8 {
        match tokio::fs::remove_file(path).await {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) if attempt < 7 => {
                let _ = e;
                tokio::time::sleep(Duration::from_millis(60)).await;
            }
            Err(e) => return Err(CoreError::Io(e)),
        }
    }
    Ok(())
}

fn partition_missing(missing: &[ByteRange], worker_count: usize) -> Vec<WorkerSlice> {
    let total_missing: u64 = missing.iter().map(ByteRange::len).sum();
    if missing.len() == 1 && worker_count > 1 {
        let r = missing[0];
        let chunk = total_missing / worker_count as u64;
        return (0..worker_count)
            .map(|i| {
                let s = r.start + (i as u64) * chunk;
                let e = if i == worker_count - 1 {
                    r.end
                } else {
                    r.start + ((i as u64) + 1) * chunk
                };
                WorkerSlice {
                    id: i,
                    atomics: Arc::new(WorkerAtomics::new(s, e, SegmentState::Active)),
                    ewma: EwmaTracker::new(0.30),
                }
            })
            .collect();
    }

    missing
        .iter()
        .enumerate()
        .map(|(i, r)| WorkerSlice {
            id: i,
            atomics: Arc::new(WorkerAtomics::new(r.start, r.end, SegmentState::Active)),
            ewma: EwmaTracker::new(0.30),
        })
        .collect()
}

async fn acquire_work(
    worker_id: usize,
    queue: &Arc<Mutex<Vec<WorkerSlice>>>,
    min_split_bytes: u64,
    allow_steal: bool,
) -> Option<Arc<WorkerAtomics>> {
    let mut q = queue.lock().await;
    if let Some(mine) = q.iter().find(|s| {
        s.id == worker_id
            && s.atomics.next_offset.load(Ordering::Acquire) < s.atomics.end.load(Ordering::Acquire)
    }) {
        return Some(Arc::clone(&mine.atomics));
    }

    if !allow_steal {
        return None;
    }

    let steal_floor = (min_split_bytes / 4).max(64 * 1024);
    let my_bps = q
        .iter()
        .find(|s| s.id == worker_id)
        .map(|s| s.atomics.speed_bps.load(Ordering::Relaxed) as f64)
        .unwrap_or(0.0);

    let active: Vec<ActiveSegmentInfo> = q
        .iter()
        .filter_map(|s| {
            let next = s.atomics.next_offset.load(Ordering::Acquire);
            let end = s.atomics.end.load(Ordering::Acquire);
            if next < end {
                Some(ActiveSegmentInfo {
                    worker_id: s.id,
                    next_offset: next,
                    end_offset: end,
                    ewma_bps: (s.atomics.speed_bps.load(Ordering::Relaxed) as f64).max(1024.0),
                })
            } else {
                None
            }
        })
        .collect();

    let decision = choose_proportional_steal(my_bps, &active, steal_floor, 0.02)?;
    if let Some(target) = q.iter().find(|s| s.id == decision.target_worker_id) {
        let cur_next = target.atomics.next_offset.load(Ordering::Acquire);
        if decision.split_at <= cur_next.saturating_add(64 * 1024) {
            return None;
        }
        target.atomics.end.store(decision.split_at, Ordering::Release);
    }

    if let Some(mine) = q.iter().find(|s| s.id == worker_id) {
        mine.atomics.start.store(decision.split_at, Ordering::Release);
        mine.atomics
            .next_offset
            .store(decision.split_at, Ordering::Release);
        mine.atomics.end.store(decision.end_offset, Ordering::Release);
        mine.atomics
            .state
            .store(SegmentState::Stealing.to_u8(), Ordering::Release);
        Some(Arc::clone(&mine.atomics))
    } else {
        let atomics = Arc::new(WorkerAtomics::new(
            decision.split_at,
            decision.end_offset,
            SegmentState::Stealing,
        ));
        q.push(WorkerSlice {
            id: worker_id,
            atomics: Arc::clone(&atomics),
            ewma: EwmaTracker::new(0.30),
        });
        Some(atomics)
    }
}

async fn set_error_once(slot: &Arc<Mutex<Option<CoreError>>>, abort: &Arc<AtomicBool>, err: CoreError) {
    let mut guard = slot.lock().await;
    if guard.is_none() {
        *guard = Some(err);
    }
    abort.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use pd_storage::encode_hex;
    use sha2::{Digest, Sha256};
    use std::sync::atomic::AtomicBool;
    use tempfile::tempdir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_fixture_server(payload: Arc<Vec<u8>>, expired_mode: Arc<AtomicBool>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let data = Arc::clone(&payload);
                let exp = Arc::clone(&expired_mode);
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let Ok(n) = sock.read(&mut buf).await else { return };
                    if n == 0 {
                        return;
                    }
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let mut lines = req.lines();
                    let first = lines.next().unwrap_or("");
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("GET");
                    let path = parts.next().unwrap_or("/");

                    if path.contains("waf.zip") {
                        let body = b"<!doctype html><html><body>Just a moment...</body></html>";
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        if method != "HEAD" {
                            let _ = sock.write_all(body).await;
                        }
                        return;
                    }

                    if path.contains("expired") && exp.load(Ordering::Relaxed) {
                        let body = b"403 Forbidden";
                        let hdr = format!(
                            "HTTP/1.1 403 Forbidden\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        let _ = sock.write_all(body).await;
                        return;
                    }

                    let mut range_hdr: Option<&str> = None;
                    for l in lines {
                        if let Some((k, v)) = l.split_once(':') {
                            if k.eq_ignore_ascii_case("range") {
                                range_hdr = Some(v.trim());
                            }
                        }
                    }

                    let no_range = path.contains("no-range");
                    let head_403 = path.contains("get-only");
                    if method == "HEAD" {
                        if head_403 {
                            let hdr = "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                            let _ = sock.write_all(hdr.as_bytes()).await;
                            return;
                        }
                        let accept = if no_range { "" } else { "Accept-Ranges: bytes\r\n" };
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nETag: \"fix-1\"\r\n{accept}Content-Length: {}\r\nConnection: close\r\n\r\n",
                            data.len()
                        );
                        let _ = sock.write_all(hdr.as_bytes()).await;
                        return;
                    }

                    let cd_hdr = if head_403 {
                        "Content-Disposition: attachment; filename=\"real-movie.mkv\"\r\n"
                    } else {
                        ""
                    };
                    if !no_range {
                        if let Some(r) = range_hdr.as_deref().and_then(|s| s.strip_prefix("bytes=")) {
                            if let Some((s_str, e_str)) = r.split_once('-') {
                                let start: usize = s_str.parse().unwrap_or(0);
                                let end: usize = e_str
                                    .parse::<usize>()
                                    .unwrap_or(data.len() - 1)
                                    .min(data.len() - 1);
                                let slice = &data[start..=end];
                                let hdr = format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\n{cd_hdr}ETag: \"fix-1\"\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                    data.len(),
                                    slice.len()
                                );
                                let _ = sock.write_all(hdr.as_bytes()).await;
                                let _ = sock.write_all(slice).await;
                                return;
                            }
                        }
                    }

                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        data.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(&data).await;
                });
            }
        });

        format!("http://127.0.0.1:{}", addr.port())
    }

    #[tokio::test]
    async fn downloads_multi_connection_verifies_sha256_and_handles_guards() {
        let dir = tempdir().unwrap();
        let payload: Vec<u8> = (0..(2 * 1024 * 1024))
            .map(|i| ((i * 37 + (i >> 8)) & 0xff) as u8)
            .collect();
        let expected_sha = encode_hex(&Sha256::digest(&payload));

        let expired_flag = Arc::new(AtomicBool::new(true));
        let base_url = spawn_fixture_server(Arc::new(payload), Arc::clone(&expired_flag)).await;

        let engine = DownloadEngine::open(EngineConfig {
            db_path: dir.path().join("state.sqlite"),
            ram_cache_bytes: 512 * 1024,
            segment_flush_bytes: 128 * 1024,
            min_split_bytes: 256 * 1024,
            global_limit_bps: None,
        })
        .unwrap();

        // 1. Multi-connection download with exact SHA-256 verification.
        let snap = engine
            .enqueue(DownloadRequest {
                url: format!("{base_url}/ubuntu.iso"),
                save_dir: dir.path().to_path_buf(),
                connections: 4,
                expected_sha256: Some(expected_sha.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let done = engine.wait_until_settled(&snap.id).await.unwrap();
        assert_eq!(done.status, DownloadStatus::Completed);
        assert_eq!(done.sha256.as_deref(), Some(expected_sha.as_str()));
        assert!(Path::new(&done.final_path).exists());

        // 1b. Deleting with delete_from_disk=true removes the actual file from Explorer/disk!
        engine.remove_with_options(&snap.id, true).await.unwrap();
        assert!(!Path::new(&done.final_path).exists());
        assert!(engine.get_snapshot(&snap.id).await.is_none());

        // 2. Single-stream fallback when Accept-Ranges is absent.
        let fb = engine
            .enqueue(DownloadRequest {
                url: format!("{base_url}/no-range/asset.bin"),
                save_dir: dir.path().to_path_buf(),
                connections: 8,
                expected_sha256: Some(expected_sha.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let fb_done = engine.wait_until_settled(&fb.id).await.unwrap();
        assert_eq!(fb_done.status, DownloadStatus::Completed);

        // 3. HTML Block-Page Guard rejects fake HTML page on binary extension.
        let waf = engine
            .enqueue(DownloadRequest {
                url: format!("{base_url}/waf.zip"),
                save_dir: dir.path().to_path_buf(),
                ..Default::default()
            })
            .await
            .unwrap();
        let waf_done = engine.wait_until_settled(&waf.id).await.unwrap();
        assert_eq!(waf_done.status, DownloadStatus::BlockedHtml);
        assert!(!dir.path().join("waf.zip").exists());

        // 4. 403 Expired link -> Refresh URL -> Complete.
        let exp_task = engine
            .enqueue(DownloadRequest {
                url: format!("{base_url}/expired/video.mp4"),
                save_dir: dir.path().to_path_buf(),
                ..Default::default()
            })
            .await
            .unwrap();
        let exp_settled = engine.wait_until_settled(&exp_task.id).await.unwrap();
        assert_eq!(exp_settled.status, DownloadStatus::Expired);

        expired_flag.store(false, Ordering::Relaxed);
        engine
            .refresh_link(&exp_task.id, format!("{base_url}/fresh/video.mp4"), None)
            .await
            .unwrap();
        let refreshed_done = engine.wait_until_settled(&exp_task.id).await.unwrap();
        assert_eq!(refreshed_done.status, DownloadStatus::Completed);
        assert_eq!(refreshed_done.sha256.as_deref(), Some(expected_sha.as_str()));

        // 5. Removing with delete_from_disk=false removes entry but leaves file on disk.
        engine.remove_with_options(&refreshed_done.id, false).await.unwrap();
        assert!(Path::new(&refreshed_done.final_path).exists());

        // 6. Overlong JWT/token URL segment (> 300 chars) downloads cleanly without Windows os error 123.
        let jwt = format!("ag1.{}.sigtoken123", "eyJhcyI6NTg5NjUsImMiOiJBMQ".repeat(12));
        let jwt_task = engine
            .enqueue(DownloadRequest {
                url: format!("{base_url}/{jwt}"),
                save_dir: dir.path().to_path_buf(),
                connections: 4,
                expected_sha256: Some(expected_sha.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(jwt_task.filename.chars().count() <= 110);
        let jwt_done = engine.wait_until_settled(&jwt_task.id).await.unwrap();
        assert_eq!(jwt_done.status, DownloadStatus::Completed);
        assert!(Path::new(&jwt_done.final_path).exists());
        engine.remove_with_options(&jwt_done.id, true).await.unwrap();

        // 7. GET-only CDN returning 403 on HEAD falls back cleanly to GET Range & resolves Content-Disposition.
        let get_only = engine
            .enqueue(DownloadRequest {
                url: format!("{base_url}/get-only/059fae64722010b91e3f149226556408"),
                save_dir: dir.path().to_path_buf(),
                connections: 4,
                expected_sha256: Some(expected_sha.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let go_done = engine.wait_until_settled(&get_only.id).await.unwrap();
        assert_eq!(go_done.status, DownloadStatus::Completed);
        assert_eq!(go_done.filename, "real-movie.mkv");
        engine.remove_with_options(&go_done.id, true).await.unwrap();
    }

    #[tokio::test]
    async fn pause_interrupts_slow_probe_and_resumes_cleanly_without_stale_overwrite() {
        let dir = tempdir().unwrap();
        let payload: Vec<u8> = (0..(512 * 1024))
            .map(|i| ((i * 19 + (i >> 6)) & 0xff) as u8)
            .collect();
        let expected_sha = encode_hex(&Sha256::digest(&payload));

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let slow_first = Arc::new(AtomicBool::new(true));
        let slow_flag = Arc::clone(&slow_first);
        let data = Arc::new(payload);

        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let sf = Arc::clone(&slow_flag);
                let bytes = Arc::clone(&data);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = tokio::io::AsyncReadExt::read(&mut sock, &mut buf)
                        .await
                        .unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let method = first_line.split_whitespace().next().unwrap_or("GET");

                    if sf.load(Ordering::Relaxed) {
                        // Simulate slow probe/connect on first run before user hits Pause -> Resume quickly.
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }

                    if method == "HEAD" {
                        let hdr = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nETag: \"slow-1\"\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            bytes.len()
                        );
                        let _ = tokio::io::AsyncWriteExt::write_all(&mut sock, hdr.as_bytes()).await;
                        return;
                    }

                    let range_hdr = req
                        .lines()
                        .find(|l| l.to_ascii_lowercase().starts_with("range:"))
                        .and_then(|l| l.split_once(':'))
                        .map(|(_, v)| v.trim().to_string());
                    if let Some(r) = range_hdr.as_deref().and_then(|s| s.strip_prefix("bytes=")) {
                        if let Some((s_str, e_str)) = r.split_once('-') {
                            let start: usize = s_str.parse().unwrap_or(0);
                            let end: usize = e_str
                                .parse::<usize>()
                                .unwrap_or(bytes.len() - 1)
                                .min(bytes.len() - 1);
                            let slice = &bytes[start..=end];
                            let hdr = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Type: application/octet-stream\r\nETag: \"slow-1\"\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                bytes.len(),
                                slice.len()
                            );
                            let _ = tokio::io::AsyncWriteExt::write_all(&mut sock, hdr.as_bytes()).await;
                            let _ = tokio::io::AsyncWriteExt::write_all(&mut sock, slice).await;
                            return;
                        }
                    }

                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        bytes.len()
                    );
                    let _ = tokio::io::AsyncWriteExt::write_all(&mut sock, hdr.as_bytes()).await;
                    let _ = tokio::io::AsyncWriteExt::write_all(&mut sock, &bytes).await;
                });
            }
        });

        let engine = DownloadEngine::open(EngineConfig {
            db_path: dir.path().join("state-pause.sqlite"),
            ram_cache_bytes: 256 * 1024,
            segment_flush_bytes: 64 * 1024,
            min_split_bytes: 128 * 1024,
            global_limit_bps: None,
        })
        .unwrap();

        let snap = engine
            .enqueue(DownloadRequest {
                url: format!("http://127.0.0.1:{}/pause-test.bin", addr.port()),
                save_dir: dir.path().to_path_buf(),
                connections: 4,
                expected_sha256: Some(expected_sha.clone()),
                ..Default::default()
            })
            .await
            .unwrap();

        // Pause immediately while probing/connecting on slow socket.
        tokio::time::sleep(Duration::from_millis(30)).await;
        engine.pause(&snap.id).await.unwrap();
        let paused = engine.get_snapshot(&snap.id).await.unwrap();
        assert_eq!(paused.status, DownloadStatus::Paused);

        // Resume shortly afterward and verify slow generation #1 does NOT revert gen #2 back to Paused.
        slow_first.store(false, Ordering::Relaxed);
        engine.resume(&snap.id).await.unwrap();
        let done = engine.wait_until_settled(&snap.id).await.unwrap();
        assert_eq!(done.status, DownloadStatus::Completed);
        assert_eq!(done.sha256.as_deref(), Some(expected_sha.as_str()));
    }
}
