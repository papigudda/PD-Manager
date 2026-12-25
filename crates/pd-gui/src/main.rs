#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod modals;
mod theme;
mod time_util;
mod widgets;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::widget::{
    button, column, container, row, scrollable, space, text, text_input, Column, Row,
};
use iced::{window, Alignment, Element, Length, Subscription, Task, Theme};
use pd_bridge::{load_or_create_token, start_bridge_server, BridgeState};
use pd_core::{
    try_acquire_named_mutex, AppSettings, DownloadEngine, DownloadRequest, DownloadSnapshot,
    DownloadStatus, EngineConfig, MutexAcquire, OnCompleteAction, SegmentState, GUI_INSTANCE_MUTEX,
};
use tokio::sync::mpsc;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::modals::{view_modal_overlay, SettingsDraft, SettingsTab};
use crate::theme::{
    card_style, danger_btn_style, ghost_btn_style, native_btn_style, native_input_style,
    pane_style, primary_btn_style, Palette, UiThemeMode,
};
use crate::time_util::{
    current_local_clock, format_clock_hm, format_duration_compact, matches_schedule_day,
    open_in_file_explorer, register_native_messaging_host, seconds_until_next_hm,
    set_windows_autostart, trigger_os_completion_action,
};
use crate::widgets::{
    load_tray_icon, load_window_icon, pd_logo_mark, segmented_bar, sparkline,
};

fn default_app_data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("PDManager");
    }
    std::env::temp_dir().join("PDManager")
}

struct TrayHandle {
    _icon: TrayIcon,
    show_id: MenuId,
    pause_all_id: MenuId,
    quit_id: MenuId,
}

fn init_tray() -> Option<TrayHandle> {
    let menu = Menu::new();
    let show_item = MenuItem::new("Open PD Manager", true, None);
    let pause_item = MenuItem::new("Pause All Downloads", true, None);
    let quit_item = MenuItem::new("Quit PD Manager", true, None);
    let show_id = show_item.id().clone();
    let pause_all_id = pause_item.id().clone();
    let quit_id = quit_item.id().clone();
    let _ = menu.append(&show_item);
    let _ = menu.append(&pause_item);
    let _ = menu.append(&quit_item);

    let tray = TrayIconBuilder::new()
        .with_icon(load_tray_icon())
        .with_menu(Box::new(menu))
        .with_tooltip("PD Manager — Power Download Manager")
        .build()
        .ok()?;

    Some(TrayHandle {
        _icon: tray,
        show_id,
        pause_all_id,
        quit_id,
    })
}

fn main_window_settings() -> window::Settings {
    window::Settings {
        size: (1280.0, 780.0).into(),
        min_size: Some((720.0, 500.0).into()),
        icon: load_window_icon(),
        exit_on_close_request: false,
        ..Default::default()
    }
}

fn popout_window_settings() -> window::Settings {
    window::Settings {
        size: (460.0, 290.0).into(),
        min_size: Some((380.0, 240.0).into()),
        icon: load_window_icon(),
        exit_on_close_request: false,
        ..Default::default()
    }
}

fn wake_existing_instance(port: u16, token: &str, start_in_background: bool) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let req = if start_in_background {
        format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n")
    } else {
        format!(
            "POST /api/ui/show-main HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    };
    if stream.write_all(req.as_bytes()).is_err() || stream.flush().is_err() {
        return false;
    }

    let mut resp_buf = [0u8; 1024];
    let mut total = 0usize;
    while total < resp_buf.len() {
        match stream.read(&mut resp_buf[total..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => total += n,
        }
    }
    if total == 0 {
        return false;
    }
    let resp = String::from_utf8_lossy(&resp_buf[..total]);
    if start_in_background {
        resp.contains("pd-manager")
    } else {
        resp.starts_with("HTTP/1.1 200") || resp.starts_with("HTTP/1.0 200")
    }
}

pub fn main() -> iced::Result {
    let start_in_background = std::env::args()
        .skip(1)
        .any(|a| a.eq_ignore_ascii_case("--background") || a.eq_ignore_ascii_case("--minimized"));

    let data_dir = default_app_data_dir();
    let settings_path = data_dir.join("settings.json");
    let app_settings = AppSettings::load_or_default(&settings_path);
    let token = load_or_create_token(&data_dir.join("bridge-token.txt"))
        .unwrap_or_else(|_| "pd_local_fallback_token_0001".into());
    let bridge_port = app_settings.bridge_port;

    let _instance_guard = match try_acquire_named_mutex(GUI_INSTANCE_MUTEX) {
        MutexAcquire::Acquired(guard) => guard,
        MutexAcquire::AlreadyExists => {
            if !start_in_background {
                for _ in 0..25 {
                    if wake_existing_instance(bridge_port, &token, false) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(120));
                }
            }
            return Ok(());
        }
    };

    if !data_dir.join("com.pdmanager.host.json").exists() {
        let _ = register_native_messaging_host(&data_dir, None);
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let save_dir = PathBuf::from(&app_settings.default_save_dir);
    let engine = DownloadEngine::open(EngineConfig {
        db_path: data_dir.join("pd-state.sqlite"),
        ram_cache_bytes: app_settings.ram_cache_mb.clamp(4, 256) * 1024 * 1024,
        segment_flush_bytes: app_settings.segment_flush_kb.clamp(128, 8192) * 1024,
        min_split_bytes: app_settings.min_split_kb.clamp(128, 16384) * 1024,
        global_limit_bps: app_settings.global_limit_bps(),
    })
    .expect("open PD Manager state database");

    runtime.block_on(engine.apply_settings(&app_settings));

    let (show_main_tx, show_main_rx) = mpsc::unbounded_channel();
    let show_rx_slot = Arc::new(Mutex::new(Some(show_main_rx)));

    let bridge_engine = Arc::clone(&engine);
    let bridge_token = token.clone();
    let bridge_save = save_dir.clone();
    let bridge_settings_path = settings_path.clone();
    let bridge_bind_res = runtime.block_on(async move {
        let mut state = BridgeState::new(bridge_engine, bridge_token, bridge_save);
        state.settings_path = Some(bridge_settings_path);
        state.bridge_port = bridge_port;
        state.show_main_tx = Some(show_main_tx);
        start_bridge_server(state, bridge_port).await
    });
    let initial_toast = match bridge_bind_res {
        Ok(_) => None,
        Err(err) => {
            if err.kind() == std::io::ErrorKind::AddrInUse
                && wake_existing_instance(bridge_port, &token, start_in_background)
            {
                return Ok(());
            }
            Some(format!("Bridge port {bridge_port} unavailable: {err}"))
        }
    };

    iced::daemon(
        move || {
            let rx = show_rx_slot
                .lock()
                .ok()
                .and_then(|mut g| g.take())
                .unwrap_or_else(|| mpsc::unbounded_channel().1);
            PdGuiApp::new(
                Arc::clone(&engine),
                data_dir.clone(),
                app_settings.clone(),
                token.clone(),
                rx,
                start_in_background,
                initial_toast.clone(),
            )
        },
        PdGuiApp::update,
        PdGuiApp::view,
    )
    .title(PdGuiApp::window_title)
    .theme(PdGuiApp::window_theme)
    .subscription(PdGuiApp::subscription)
    .run()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavFilter {
    All,
    Active,
    Completed,
    Paused,
    Attention,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectorTab {
    Segments,
    Details,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartTimingMode {
    StartNow,
    QueueLater,
    DelayMinutes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeleteTarget {
    pub id: String,
    pub filename: String,
    pub final_path: String,
    pub staging_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ActiveModal {
    None,
    NewDownload,
    Scheduler,
    Settings,
    ConfirmDelete(DeleteTarget),
    RefreshLink {
        id: String,
        filename: String,
        url_input: String,
    },
}

pub(crate) struct PdGuiApp {
    pub(crate) main_window: Option<window::Id>,
    pub(crate) popup_windows: HashMap<window::Id, String>,
    show_main_rx: mpsc::UnboundedReceiver<()>,
    pub(crate) engine: Arc<DownloadEngine>,
    pub(crate) data_dir: PathBuf,
    pub(crate) settings: AppSettings,
    pub(crate) draft: SettingsDraft,
    pub(crate) settings_tab: SettingsTab,
    pub(crate) bridge_token: String,
    pub(crate) tray_ready: bool,
    tray: Option<TrayHandle>,
    pub(crate) theme_mode: UiThemeMode,
    pub(crate) sidebar_open: bool,
    pub(crate) inspector_open: bool,
    pub(crate) inspector_tab: InspectorTab,
    pub(crate) filter: NavFilter,
    pub(crate) search: String,
    pub(crate) tasks: Vec<DownloadSnapshot>,
    pub(crate) selected_id: Option<String>,
    pub(crate) sparkline_mbps: Vec<f32>,
    pub(crate) modal: ActiveModal,

    // New Download form fields
    pub(crate) new_url: String,
    pub(crate) new_filename: String,
    pub(crate) new_folder: String,
    pub(crate) new_conns: String,
    pub(crate) new_tls_profile: String,
    pub(crate) new_sha256: String,
    pub(crate) new_auto_categorize: bool,
    pub(crate) new_timing_mode: StartTimingMode,
    pub(crate) new_delay_mins: String,

    // Confirm delete checkbox
    pub(crate) delete_from_disk_checked: bool,

    // Scheduler / Countdown Timer runtime state
    pub(crate) delay_until_epoch: Option<u64>,
    pub(crate) delay_minutes_input: String,
    last_clock_hm: (u8, u8),
    scheduled_run_active: bool,
    pending_completion_countdown: Option<(OnCompleteAction, u64)>,
    last_power_tick_epoch: u64,

    pub(crate) status_toast: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FolderPickTarget {
    NewDownloadDir,
    DefaultSaveDir,
    TempStagingDir,
    CatCompressed,
    CatPrograms,
    CatVideo,
    CatAudio,
    CatPictures,
    CatDocuments,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Tick,
    SnapshotsLoaded(Vec<DownloadSnapshot>),
    ToggleTheme,
    ToggleSidebar,
    ToggleInspector,
    SelectFilter(NavFilter),
    SearchChanged(String),
    SelectTask(String),
    SelectInspectorTab(InspectorTab),
    OpenModal(ActiveModal),

    // New download modal
    NewUrlChanged(String),
    NewFilenameChanged(String),
    NewFolderChanged(String),
    NewConnsChanged(String),
    NewTlsChanged(String),
    NewShaChanged(String),
    NewAutoCategorizeToggled(bool),
    PickFolder(FolderPickTarget),
    FolderPicked(FolderPickTarget, Option<PathBuf>),
    NewTimingChanged(StartTimingMode),
    NewDelayMinsChanged(String),
    SubmitNewDownload,

    // Task actions
    PauseTask(String),
    ResumeTask(String),
    RequestDelete(String),
    ToggleDeleteFromDiskChecked(bool),
    ConfirmDelete { id: String, delete_from_disk: bool },
    OpenRefreshModal(String),
    RefreshUrlChanged(String),
    SubmitRefreshLink(String),
    RevealInExplorer(String),
    PauseAll,
    ResumeAll,
    CycleBandwidthCap,
    WindowCloseRequested(window::Id),
    ShowMainWindow,
    OpenPopout(String),
    RegisterNativeHost,
    NoOp,

    // Scheduler & Timer actions
    StartDelayTimer(u64),
    DelayMinutesInputChanged(String),
    ApplyCustomDelayTimer,
    ClearDelayTimer,
    CancelPendingPowerAction,

    // Settings modal actions
    SelectSettingsTab(SettingsTab),
    SaveSettings,
    CancelSettings,
    ResetSettingsToDefaults,
    DraftDarkTheme(bool),
    DraftLaunchOnStartup(bool),
    DraftMinimizeToTray(bool),
    DraftShowToast(bool),
    DraftPlaySound(bool),
    DraftConfirmDelete(bool),
    DraftDefaultDeleteFiles(bool),
    DraftShowSidebar(bool),
    DraftShowInspector(bool),
    DraftDefaultSaveDir(String),
    DraftTempStagingDir(String),
    DraftAutoCategorize(bool),
    DraftCatCompressed(String),
    DraftCatPrograms(String),
    DraftCatVideo(String),
    DraftCatAudio(String),
    DraftCatPictures(String),
    DraftCatDocuments(String),
    DraftConflictPolicy(pd_core::ConflictPolicy),
    DraftDefaultConns(String),
    DraftMaxConcurrent(String),
    DraftDynamicSeg(bool),
    DraftEnableAimd(bool),
    DraftMinSplitKb(String),
    DraftSpeedSmoothing(pd_core::SpeedSmoothing),
    DraftLimitEnabled(bool),
    DraftLimitMbps(String),
    DraftConnectTimeout(String),
    DraftReadTimeout(String),
    DraftMaxRetries(String),
    DraftRetryDelay(String),
    DraftTlsProfile(String),
    DraftCapturedExts(String),
    DraftMinCaptureMb(String),
    DraftIgnoredDomains(String),
    DraftHtmlGuard(bool),
    DraftAutoSha256(bool),
    DraftProxyMode(pd_core::ProxyMode),
    DraftProxyUrl(String),
    DraftProxyUser(String),
    DraftProxyPass(String),
    DraftForwardHeaders(bool),
    DraftStartEnabled(bool),
    DraftStartHour(String),
    DraftStartMinute(String),
    DraftStopEnabled(bool),
    DraftStopHour(String),
    DraftStopMinute(String),
    DraftResumePausedOnStart(bool),
    DraftScheduleDays(pd_core::ScheduleDays),
    DraftOnComplete(OnCompleteAction),
    DraftRamCacheMb(String),
    DraftFlushKb(String),
    DraftBridgePort(String),
    DraftNtfsSparse(bool),
}

impl PdGuiApp {
    fn shutdown(&mut self) -> Task<Message> {
        self.tray = None;
        iced::exit()
    }

    fn new(
        engine: Arc<DownloadEngine>,
        data_dir: PathBuf,
        settings: AppSettings,
        bridge_token: String,
        show_main_rx: mpsc::UnboundedReceiver<()>,
        start_in_background: bool,
        initial_toast: Option<String>,
    ) -> (Self, Task<Message>) {
        let tray = init_tray();
        let tray_ready = tray.is_some();
        let now = current_local_clock();
        let theme_mode = if settings.dark_theme {
            UiThemeMode::ObsidianDark
        } else {
            UiThemeMode::Light
        };
        let draft = SettingsDraft::from_settings(&settings);
        let (main_window, open_task) = if start_in_background {
            (None, Task::none())
        } else {
            let (id, t) = window::open(main_window_settings());
            (Some(id), t.map(|_| Message::NoOp))
        };
        let app = Self {
            main_window,
            popup_windows: HashMap::new(),
            show_main_rx,
            engine: Arc::clone(&engine),
            data_dir,
            theme_mode,
            sidebar_open: settings.show_sidebar,
            inspector_open: settings.show_inspector,
            new_folder: settings.default_save_dir.clone(),
            new_conns: settings.default_connections.to_string(),
            new_tls_profile: settings.tls_profile.clone(),
            new_auto_categorize: settings.auto_categorize,
            delete_from_disk_checked: settings.default_delete_files_on_remove,
            settings,
            draft,
            settings_tab: SettingsTab::General,
            bridge_token,
            tray_ready,
            tray,
            inspector_tab: InspectorTab::Segments,
            filter: NavFilter::All,
            search: String::new(),
            tasks: Vec::new(),
            selected_id: None,
            sparkline_mbps: vec![0.0; 24],
            modal: ActiveModal::None,
            new_url: String::new(),
            new_filename: String::new(),
            new_sha256: String::new(),
            new_timing_mode: StartTimingMode::StartNow,
            new_delay_mins: "5".into(),
            delay_until_epoch: None,
            delay_minutes_input: "15".into(),
            last_clock_hm: (now.hour, now.minute),
            scheduled_run_active: false,
            pending_completion_countdown: None,
            last_power_tick_epoch: now.epoch_secs,
            status_toast: initial_toast,
        };
        let load = Task::perform(
            async move { engine.list_snapshots().await },
            Message::SnapshotsLoaded,
        );
        (app, Task::batch([open_task, load]))
    }

    fn window_title(&self, wid: window::Id) -> String {
        if let Some(tid) = self.popup_windows.get(&wid) {
            if let Some(t) = self.tasks.iter().find(|t| &t.id == tid) {
                return format!("{} — PD Manager", t.filename);
            }
            return "Download Progress — PD Manager".into();
        }
        "PD Manager — Power Download Manager".into()
    }

    fn window_theme(&self, _wid: window::Id) -> Theme {
        match self.theme_mode {
            UiThemeMode::Light => Theme::Light,
            UiThemeMode::ObsidianDark => Theme::Dark,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(Duration::from_millis(250)).map(|_| Message::Tick),
            window::close_requests().map(Message::WindowCloseRequested),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => self.handle_tick(),

            Message::SnapshotsLoaded(mut snaps) => {
                snaps.sort_by(|a, b| b.id.cmp(&a.id));
                let total_mbps: f32 = snaps
                    .iter()
                    .filter(|s| s.status == DownloadStatus::Downloading)
                    .map(|s| s.speed_bps as f32 / 1_048_576.0)
                    .sum();
                self.sparkline_mbps.push(total_mbps);
                if self.sparkline_mbps.len() > 24 {
                    self.sparkline_mbps.remove(0);
                }
                if self.selected_id.is_none()
                    || !snaps.iter().any(|s| Some(&s.id) == self.selected_id.as_ref())
                {
                    self.selected_id = snaps.first().map(|s| s.id.clone());
                }
                self.tasks = snaps;
                self.evaluate_schedule_completion()
            }

            Message::ToggleTheme => {
                self.theme_mode = match self.theme_mode {
                    UiThemeMode::Light => UiThemeMode::ObsidianDark,
                    UiThemeMode::ObsidianDark => UiThemeMode::Light,
                };
                self.settings.dark_theme = self.theme_mode == UiThemeMode::ObsidianDark;
                self.draft.dark_theme = self.settings.dark_theme;
                let _ = self.settings.save(&self.data_dir.join("settings.json"));
                Task::none()
            }
            Message::ToggleSidebar => {
                self.sidebar_open = !self.sidebar_open;
                Task::none()
            }
            Message::ToggleInspector => {
                self.inspector_open = !self.inspector_open;
                Task::none()
            }
            Message::SelectFilter(f) => {
                self.filter = f;
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search = q;
                Task::none()
            }
            Message::SelectTask(id) => {
                self.selected_id = Some(id);
                Task::none()
            }
            Message::SelectInspectorTab(t) => {
                self.inspector_tab = t;
                Task::none()
            }

            Message::OpenModal(m) => {
                if matches!(m, ActiveModal::Settings | ActiveModal::Scheduler) {
                    self.draft = SettingsDraft::from_settings(&self.settings);
                } else if matches!(m, ActiveModal::NewDownload) {
                    self.new_folder = self.settings.default_save_dir.clone();
                    self.new_conns = self.settings.default_connections.to_string();
                    self.new_tls_profile = self.settings.tls_profile.clone();
                    self.new_auto_categorize = self.settings.auto_categorize;
                }
                self.modal = m;
                Task::none()
            }

            Message::NewUrlChanged(u) => {
                self.new_url = u;
                Task::none()
            }
            Message::NewFilenameChanged(f) => {
                self.new_filename = f;
                Task::none()
            }
            Message::NewFolderChanged(f) => {
                self.new_folder = f;
                self.new_auto_categorize = false;
                Task::none()
            }
            Message::PickFolder(target) => {
                let initial = match target {
                    FolderPickTarget::NewDownloadDir => self.new_folder.clone(),
                    FolderPickTarget::DefaultSaveDir => self.draft.default_save_dir.clone(),
                    FolderPickTarget::TempStagingDir => self.draft.temp_staging_dir.clone(),
                    FolderPickTarget::CatCompressed => self.draft.cat_compressed.clone(),
                    FolderPickTarget::CatPrograms => self.draft.cat_programs.clone(),
                    FolderPickTarget::CatVideo => self.draft.cat_video.clone(),
                    FolderPickTarget::CatAudio => self.draft.cat_audio.clone(),
                    FolderPickTarget::CatPictures => self.draft.cat_pictures.clone(),
                    FolderPickTarget::CatDocuments => self.draft.cat_documents.clone(),
                };
                Task::perform(
                    tokio::task::spawn_blocking(move || {
                        let p = PathBuf::from(initial.trim());
                        let hint = if p.exists() { Some(p) } else { None };
                        pd_core::pick_folder_dialog(hint.as_deref(), Some("Select Download Folder"))
                    }),
                    move |res| Message::FolderPicked(target, res.ok().flatten()),
                )
            }
            Message::FolderPicked(target, maybe_path) => {
                if let Some(path) = maybe_path {
                    let s = path.to_string_lossy().into_owned();
                    match target {
                        FolderPickTarget::NewDownloadDir => {
                            self.new_folder = s;
                            self.new_auto_categorize = false;
                        }
                        FolderPickTarget::DefaultSaveDir => self.draft.default_save_dir = s,
                        FolderPickTarget::TempStagingDir => self.draft.temp_staging_dir = s,
                        FolderPickTarget::CatCompressed => self.draft.cat_compressed = s,
                        FolderPickTarget::CatPrograms => self.draft.cat_programs = s,
                        FolderPickTarget::CatVideo => self.draft.cat_video = s,
                        FolderPickTarget::CatAudio => self.draft.cat_audio = s,
                        FolderPickTarget::CatPictures => self.draft.cat_pictures = s,
                        FolderPickTarget::CatDocuments => self.draft.cat_documents = s,
                    }
                }
                Task::none()
            }
            Message::NewConnsChanged(c) => {
                self.new_conns = c;
                Task::none()
            }
            Message::NewTlsChanged(t) => {
                self.new_tls_profile = t;
                Task::none()
            }
            Message::NewShaChanged(s) => {
                self.new_sha256 = s;
                Task::none()
            }
            Message::NewAutoCategorizeToggled(v) => {
                self.new_auto_categorize = v;
                Task::none()
            }
            Message::NewTimingChanged(m) => {
                self.new_timing_mode = m;
                Task::none()
            }
            Message::NewDelayMinsChanged(v) => {
                self.new_delay_mins = v;
                Task::none()
            }

            Message::SubmitNewDownload => {
                let url = self.new_url.trim().to_string();
                if !url.starts_with("http://") && !url.starts_with("https://") {
                    self.status_toast = Some("Enter a valid http:// or https:// URL".into());
                    return Task::none();
                }
                let filename = {
                    let trimmed = self.new_filename.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                };
                let use_auto_cat = self.new_auto_categorize;
                let save_dir = if use_auto_cat {
                    let probe_name = filename
                        .clone()
                        .unwrap_or_else(|| url.split('/').last().unwrap_or("file.bin").into());
                    self.settings.resolve_save_dir_for(&probe_name)
                } else if self.new_folder.trim().is_empty() {
                    PathBuf::from(&self.settings.default_save_dir)
                } else {
                    PathBuf::from(self.new_folder.trim())
                };
                let conns = self
                    .new_conns
                    .trim()
                    .parse::<usize>()
                    .unwrap_or(self.settings.default_connections)
                    .clamp(1, 32);
                let sha = {
                    let trimmed = self.new_sha256.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                };
                let (start_immediately, scheduled_start_epoch) = match self.new_timing_mode {
                    StartTimingMode::StartNow => (true, None),
                    StartTimingMode::QueueLater => (false, None),
                    StartTimingMode::DelayMinutes => {
                        let mins = self
                            .new_delay_mins
                            .trim()
                            .parse::<u64>()
                            .unwrap_or(5)
                            .clamp(1, 1440);
                        let now = current_local_clock().epoch_secs;
                        self.scheduled_run_active = true;
                        (true, Some(now + mins * 60))
                    }
                };

                let tls_profile = self.new_tls_profile.clone();
                self.new_url.clear();
                self.new_filename.clear();
                self.new_sha256.clear();
                self.modal = ActiveModal::None;
                self.status_toast = Some(match scheduled_start_epoch {
                    Some(_) => "Scheduled download added to queue".into(),
                    None if !start_immediately => "Added download to queue".into(),
                    None => "Started download".into(),
                });

                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let _ = eng
                            .enqueue(DownloadRequest {
                                url,
                                save_dir,
                                filename,
                                connections: conns,
                                aimd: true,
                                expected_sha256: sha,
                                tls_profile,
                                start_immediately,
                                scheduled_start_epoch,
                                auto_categorize: use_auto_cat,
                                ..Default::default()
                            })
                            .await;
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }

            Message::PauseTask(id) => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    t.status = DownloadStatus::Paused;
                    t.speed_bps = 0;
                    t.eta_secs = None;
                    t.connections_active = 0;
                }
                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let _ = eng.pause(&id).await;
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }
            Message::ResumeTask(id) => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    if t.status != DownloadStatus::Completed {
                        t.status = DownloadStatus::Probing;
                        t.error_message = None;
                    }
                }
                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let _ = eng.resume(&id).await;
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }

            Message::RequestDelete(id) => {
                if !self.settings.confirm_delete {
                    let del_disk = self.settings.default_delete_files_on_remove;
                    return self.update(Message::ConfirmDelete {
                        id,
                        delete_from_disk: del_disk,
                    });
                }
                if let Some(t) = self.tasks.iter().find(|t| t.id == id) {
                    self.delete_from_disk_checked = self.settings.default_delete_files_on_remove;
                    self.modal = ActiveModal::ConfirmDelete(DeleteTarget {
                        id: t.id.clone(),
                        filename: t.filename.clone(),
                        final_path: t.final_path.clone(),
                        staging_path: t.staging_path.clone(),
                    });
                }
                Task::none()
            }
            Message::ToggleDeleteFromDiskChecked(v) => {
                self.delete_from_disk_checked = v;
                Task::none()
            }
            Message::ConfirmDelete {
                id,
                delete_from_disk,
            } => {
                self.modal = ActiveModal::None;
                self.status_toast = Some(if delete_from_disk {
                    "Deleted entry and disk file(s)".into()
                } else {
                    "Removed entry from list".into()
                });
                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let _ = eng.remove_with_options(&id, delete_from_disk).await;
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }

            Message::OpenRefreshModal(id) => {
                if let Some(t) = self.tasks.iter().find(|t| t.id == id) {
                    self.modal = ActiveModal::RefreshLink {
                        id: t.id.clone(),
                        filename: t.filename.clone(),
                        url_input: t.url.clone(),
                    };
                }
                Task::none()
            }
            Message::RefreshUrlChanged(u) => {
                if let ActiveModal::RefreshLink { url_input, .. } = &mut self.modal {
                    *url_input = u;
                }
                Task::none()
            }
            Message::SubmitRefreshLink(id) => {
                let new_url = match &self.modal {
                    ActiveModal::RefreshLink { url_input, .. } => url_input.trim().to_string(),
                    _ => String::new(),
                };
                if !new_url.starts_with("http://") && !new_url.starts_with("https://") {
                    self.status_toast = Some("Enter a valid replacement http/https URL".into());
                    return Task::none();
                }
                self.modal = ActiveModal::None;
                self.status_toast = Some("Refreshed URL and resumed download".into());
                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let _ = eng.refresh_link(&id, new_url, None).await;
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }

            Message::RevealInExplorer(path_str) => {
                open_in_file_explorer(&path_str);
                Task::none()
            }

            Message::PauseAll => {
                let ids: Vec<String> = self
                    .tasks
                    .iter()
                    .filter(|t| matches!(t.status, DownloadStatus::Downloading | DownloadStatus::Probing))
                    .map(|t| t.id.clone())
                    .collect();
                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        for id in ids {
                            let _ = eng.pause(&id).await;
                        }
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }
            Message::ResumeAll => {
                let ids: Vec<String> = self
                    .tasks
                    .iter()
                    .filter(|t| matches!(t.status, DownloadStatus::Paused | DownloadStatus::Queued))
                    .map(|t| t.id.clone())
                    .collect();
                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        for id in ids {
                            let _ = eng.resume(&id).await;
                        }
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }

            Message::CycleBandwidthCap => {
                if !self.settings.global_limit_enabled {
                    self.settings.global_limit_enabled = true;
                    self.settings.global_limit_mbps = 50.0;
                } else if self.settings.global_limit_mbps > 30.0 {
                    self.settings.global_limit_mbps = 25.0;
                } else if self.settings.global_limit_mbps > 15.0 {
                    self.settings.global_limit_mbps = 10.0;
                } else {
                    self.settings.global_limit_enabled = false;
                }
                self.engine
                    .set_bandwidth_limit(self.settings.global_limit_bps());
                let _ = self.settings.save(&self.data_dir.join("settings.json"));
                Task::none()
            }

            // Countdown Timer
            Message::StartDelayTimer(mins) => {
                let now = current_local_clock().epoch_secs;
                self.delay_until_epoch = Some(now + mins.max(1) * 60);
                self.scheduled_run_active = true;
                self.status_toast = Some(format!("Timer set: Queue starts in {mins} min"));
                Task::none()
            }
            Message::DelayMinutesInputChanged(v) => {
                self.delay_minutes_input = v;
                Task::none()
            }
            Message::ApplyCustomDelayTimer => {
                let mins = self
                    .delay_minutes_input
                    .trim()
                    .parse::<u64>()
                    .unwrap_or(15)
                    .clamp(1, 1440);
                self.update(Message::StartDelayTimer(mins))
            }
            Message::ClearDelayTimer => {
                self.delay_until_epoch = None;
                self.status_toast = Some("Queue countdown timer cleared".into());
                Task::none()
            }
            Message::CancelPendingPowerAction => {
                self.pending_completion_countdown = None;
                self.status_toast = Some("Cancelled completion power action".into());
                Task::none()
            }

            // Settings modal
            Message::SelectSettingsTab(t) => {
                self.settings_tab = t;
                Task::none()
            }
            Message::CancelSettings => {
                self.modal = ActiveModal::None;
                Task::none()
            }
            Message::ResetSettingsToDefaults => {
                self.draft = SettingsDraft::from_settings(&AppSettings::default());
                Task::none()
            }
            Message::SaveSettings => {
                let prev_autostart = self.settings.launch_on_startup;
                let updated = self.draft.into_settings(&self.settings);
                if updated.launch_on_startup != prev_autostart {
                    set_windows_autostart(updated.launch_on_startup);
                }
                self.theme_mode = if updated.dark_theme {
                    UiThemeMode::ObsidianDark
                } else {
                    UiThemeMode::Light
                };
                self.sidebar_open = updated.show_sidebar;
                self.inspector_open = updated.show_inspector;
                let _ = updated.save(&self.data_dir.join("settings.json"));
                self.settings = updated.clone();
                self.modal = ActiveModal::None;
                self.status_toast = Some("Settings saved and applied".into());

                let eng = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        eng.apply_settings(&updated).await;
                        eng.list_snapshots().await
                    },
                    Message::SnapshotsLoaded,
                )
            }

            // Draft setters
            Message::DraftDarkTheme(v) => {
                self.draft.dark_theme = v;
                Task::none()
            }
            Message::DraftLaunchOnStartup(v) => {
                self.draft.launch_on_startup = v;
                Task::none()
            }
            Message::DraftMinimizeToTray(v) => {
                self.draft.minimize_to_tray = v;
                Task::none()
            }
            Message::DraftShowToast(v) => {
                self.draft.show_completion_toast = v;
                Task::none()
            }
            Message::DraftPlaySound(v) => {
                self.draft.play_completion_sound = v;
                Task::none()
            }
            Message::DraftConfirmDelete(v) => {
                self.draft.confirm_delete = v;
                Task::none()
            }
            Message::DraftDefaultDeleteFiles(v) => {
                self.draft.default_delete_files_on_remove = v;
                Task::none()
            }
            Message::DraftShowSidebar(v) => {
                self.draft.show_sidebar = v;
                Task::none()
            }
            Message::DraftShowInspector(v) => {
                self.draft.show_inspector = v;
                Task::none()
            }
            Message::DraftDefaultSaveDir(v) => {
                self.draft.default_save_dir = v;
                Task::none()
            }
            Message::DraftTempStagingDir(v) => {
                self.draft.temp_staging_dir = v;
                Task::none()
            }
            Message::DraftAutoCategorize(v) => {
                self.draft.auto_categorize = v;
                Task::none()
            }
            Message::DraftCatCompressed(v) => {
                self.draft.cat_compressed = v;
                Task::none()
            }
            Message::DraftCatPrograms(v) => {
                self.draft.cat_programs = v;
                Task::none()
            }
            Message::DraftCatVideo(v) => {
                self.draft.cat_video = v;
                Task::none()
            }
            Message::DraftCatAudio(v) => {
                self.draft.cat_audio = v;
                Task::none()
            }
            Message::DraftCatPictures(v) => {
                self.draft.cat_pictures = v;
                Task::none()
            }
            Message::DraftCatDocuments(v) => {
                self.draft.cat_documents = v;
                Task::none()
            }
            Message::DraftConflictPolicy(v) => {
                self.draft.conflict_policy = v;
                Task::none()
            }
            Message::DraftDefaultConns(v) => {
                self.draft.default_connections = v;
                Task::none()
            }
            Message::DraftMaxConcurrent(v) => {
                self.draft.max_concurrent_downloads = v;
                Task::none()
            }
            Message::DraftDynamicSeg(v) => {
                self.draft.dynamic_segmentation = v;
                Task::none()
            }
            Message::DraftEnableAimd(v) => {
                self.draft.enable_aimd = v;
                Task::none()
            }
            Message::DraftMinSplitKb(v) => {
                self.draft.min_split_kb = v;
                Task::none()
            }
            Message::DraftSpeedSmoothing(v) => {
                self.draft.speed_smoothing = v;
                Task::none()
            }
            Message::DraftLimitEnabled(v) => {
                self.draft.global_limit_enabled = v;
                Task::none()
            }
            Message::DraftLimitMbps(v) => {
                self.draft.global_limit_mbps = v;
                Task::none()
            }
            Message::DraftConnectTimeout(v) => {
                self.draft.connect_timeout_secs = v;
                Task::none()
            }
            Message::DraftReadTimeout(v) => {
                self.draft.read_timeout_secs = v;
                Task::none()
            }
            Message::DraftMaxRetries(v) => {
                self.draft.max_retries = v;
                Task::none()
            }
            Message::DraftRetryDelay(v) => {
                self.draft.retry_delay_secs = v;
                Task::none()
            }
            Message::DraftTlsProfile(v) => {
                self.draft.tls_profile = v;
                Task::none()
            }
            Message::DraftCapturedExts(v) => {
                self.draft.captured_extensions = v;
                Task::none()
            }
            Message::DraftMinCaptureMb(v) => {
                self.draft.min_capture_size_mb = v;
                Task::none()
            }
            Message::DraftIgnoredDomains(v) => {
                self.draft.ignored_domains = v;
                Task::none()
            }
            Message::DraftHtmlGuard(v) => {
                self.draft.html_block_page_guard = v;
                Task::none()
            }
            Message::DraftAutoSha256(v) => {
                self.draft.auto_verify_sha256 = v;
                Task::none()
            }
            Message::DraftProxyMode(v) => {
                self.draft.proxy_mode = v;
                Task::none()
            }
            Message::DraftProxyUrl(v) => {
                self.draft.proxy_url = v;
                Task::none()
            }
            Message::DraftProxyUser(v) => {
                self.draft.proxy_username = v;
                Task::none()
            }
            Message::DraftProxyPass(v) => {
                self.draft.proxy_password = v;
                Task::none()
            }
            Message::DraftForwardHeaders(v) => {
                self.draft.forward_extension_headers = v;
                Task::none()
            }
            Message::DraftStartEnabled(v) => {
                self.draft.start_enabled = v;
                Task::none()
            }
            Message::DraftStartHour(v) => {
                self.draft.start_hour = v;
                Task::none()
            }
            Message::DraftStartMinute(v) => {
                self.draft.start_minute = v;
                Task::none()
            }
            Message::DraftStopEnabled(v) => {
                self.draft.stop_enabled = v;
                Task::none()
            }
            Message::DraftStopHour(v) => {
                self.draft.stop_hour = v;
                Task::none()
            }
            Message::DraftStopMinute(v) => {
                self.draft.stop_minute = v;
                Task::none()
            }
            Message::DraftResumePausedOnStart(v) => {
                self.draft.resume_paused_on_start = v;
                Task::none()
            }
            Message::DraftScheduleDays(v) => {
                self.draft.schedule_days = v;
                Task::none()
            }
            Message::DraftOnComplete(v) => {
                self.draft.on_complete = v;
                Task::none()
            }
            Message::DraftRamCacheMb(v) => {
                self.draft.ram_cache_mb = v;
                Task::none()
            }
            Message::DraftFlushKb(v) => {
                self.draft.segment_flush_kb = v;
                Task::none()
            }
            Message::DraftBridgePort(v) => {
                self.draft.bridge_port = v;
                Task::none()
            }
            Message::DraftNtfsSparse(v) => {
                self.draft.use_ntfs_sparse = v;
                Task::none()
            }
            Message::WindowCloseRequested(wid) => {
                if self.main_window == Some(wid) {
                    if self.settings.minimize_to_tray {
                        self.main_window = None;
                        self.status_toast = Some("PD Manager running in background tray".into());
                        return window::close(wid);
                    }
                    return self.shutdown();
                }
                if self.popup_windows.remove(&wid).is_some() {
                    return window::close(wid);
                }
                window::close(wid)
            }
            Message::ShowMainWindow => {
                if let Some(id) = self.main_window {
                    return window::gain_focus(id);
                }
                let (id, task) = window::open(main_window_settings());
                self.main_window = Some(id);
                task.map(|_| Message::NoOp)
            }
            Message::OpenPopout(task_id) => {
                if let Some((&existing_wid, _)) = self
                    .popup_windows
                    .iter()
                    .find(|(_, tid)| **tid == task_id)
                {
                    return window::gain_focus(existing_wid);
                }
                let (wid, task) = window::open(popout_window_settings());
                self.popup_windows.insert(wid, task_id);
                task.map(|_| Message::NoOp)
            }
            Message::RegisterNativeHost => {
                match register_native_messaging_host(&self.data_dir, None) {
                    Ok(path) => {
                        self.status_toast =
                            Some(format!("Registered Chrome/Edge Host: {}", path.display()));
                    }
                    Err(e) => {
                        self.status_toast = Some(format!("Native host error: {e}"));
                    }
                }
                Task::none()
            }
            Message::NoOp => Task::none(),
        }
    }

    fn handle_tick(&mut self) -> Task<Message> {
        let mut wake_main = false;
        while self.show_main_rx.try_recv().is_ok() {
            wake_main = true;
        }
        while let Ok(tev) = TrayIconEvent::receiver().try_recv() {
            match tev {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    wake_main = true;
                }
                _ => {}
            }
        }
        let mut quit_requested = false;
        let mut pause_all_requested = false;
        if let Some(tray) = &self.tray {
            while let Ok(ev) = MenuEvent::receiver().try_recv() {
                if ev.id == tray.quit_id {
                    quit_requested = true;
                    break;
                } else if ev.id == tray.pause_all_id {
                    pause_all_requested = true;
                } else if ev.id == tray.show_id {
                    wake_main = true;
                }
            }
        }
        if quit_requested {
            return self.shutdown();
        }
        if pause_all_requested {
            return self.update(Message::PauseAll);
        }
        if wake_main {
            let show_task = self.update(Message::ShowMainWindow);
            let eng = Arc::clone(&self.engine);
            let refresh_task = Task::perform(
                async move { eng.list_snapshots().await },
                Message::SnapshotsLoaded,
            );
            return Task::batch([show_task, refresh_task]);
        }

        let now = current_local_clock();

        // Pending completion countdown banner tick (1Hz)
        if now.epoch_secs != self.last_power_tick_epoch {
            self.last_power_tick_epoch = now.epoch_secs;
            if let Some((action, rem)) = self.pending_completion_countdown {
                if rem <= 1 {
                    self.pending_completion_countdown = None;
                    if action == OnCompleteAction::ExitApp {
                        return self.shutdown();
                    }
                    trigger_os_completion_action(action);
                } else {
                    self.pending_completion_countdown = Some((action, rem - 1));
                }
            }
        }

        // Evaluate quick countdown timer
        if let Some(target_ts) = self.delay_until_epoch {
            if now.epoch_secs >= target_ts {
                self.delay_until_epoch = None;
                self.scheduled_run_active = true;
                self.status_toast = Some("Timer triggered: Starting queued downloads".into());
                return self.start_scheduled_queue();
            }
        }

        // Evaluate daily start/stop clock
        let now_hm = (now.hour, now.minute);
        if now_hm != self.last_clock_hm {
            self.last_clock_hm = now_hm;
            let sch = &self.settings.schedule;
            if matches_schedule_day(sch.days, now.day_of_week) {
                if sch.start_enabled && now_hm == (sch.start_hour, sch.start_minute) {
                    self.scheduled_run_active = true;
                    self.status_toast = Some(format!(
                        "Schedule started queue ({})",
                        format_clock_hm(sch.start_hour, sch.start_minute)
                    ));
                    return self.start_scheduled_queue();
                }
                if sch.stop_enabled && now_hm == (sch.stop_hour, sch.stop_minute) {
                    self.scheduled_run_active = false;
                    self.status_toast = Some(format!(
                        "Schedule stop time reached ({}) — pausing",
                        format_clock_hm(sch.stop_hour, sch.stop_minute)
                    ));
                    return self.update(Message::PauseAll);
                }
            }
        }

        let eng = Arc::clone(&self.engine);
        let has_due_scheduled = self.tasks.iter().any(|t| {
            t.status == DownloadStatus::Queued
                && t.scheduled_start_epoch
                    .map(|ts| ts <= now.epoch_secs)
                    .unwrap_or(false)
        });
        Task::perform(
            async move {
                if has_due_scheduled {
                    eng.promote_queued().await;
                }
                eng.list_snapshots().await
            },
            Message::SnapshotsLoaded,
        )
    }

    fn start_scheduled_queue(&self) -> Task<Message> {
        let resume_paused = self.settings.schedule.resume_paused_on_start;
        let ids: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| {
                t.status == DownloadStatus::Queued
                    || (resume_paused && t.status == DownloadStatus::Paused)
            })
            .map(|t| t.id.clone())
            .collect();
        let eng = Arc::clone(&self.engine);
        Task::perform(
            async move {
                for id in ids {
                    let _ = eng.resume(&id).await;
                }
                eng.list_snapshots().await
            },
            Message::SnapshotsLoaded,
        )
    }

    fn evaluate_schedule_completion(&mut self) -> Task<Message> {
        if !self.scheduled_run_active {
            return Task::none();
        }
        let still_running = self.tasks.iter().any(|t| {
            matches!(
                t.status,
                DownloadStatus::Probing | DownloadStatus::Downloading | DownloadStatus::Queued
            )
        });
        if still_running {
            return Task::none();
        }
        self.scheduled_run_active = false;
        let action = self.settings.schedule.on_complete;
        match action {
            OnCompleteAction::DoNothing | OnCompleteAction::PauseAll => {
                self.status_toast = Some("All scheduled downloads finished".into());
            }
            OnCompleteAction::ExitApp | OnCompleteAction::SleepPc | OnCompleteAction::ShutdownPc => {
                self.pending_completion_countdown = Some((action, 15));
            }
        }
        Task::none()
    }

    fn view(&self, wid: window::Id) -> Element<'_, Message> {
        let p = Palette::for_mode(self.theme_mode);
        if let Some(task_id) = self.popup_windows.get(&wid) {
            return self.view_popout_window(p, task_id);
        }
        let toolbar = self.view_toolbar(p);

        let power_banner: Option<Element<'_, Message>> =
            self.pending_completion_countdown.map(|(act, rem)| {
                container(
                    row![
                        text(format!(
                            "Scheduled downloads complete — executing '{}' in {rem}s",
                            act
                        ))
                        .size(12)
                        .color(iced::Color::WHITE),
                        space::horizontal(),
                        button(text("Cancel Action").size(11))
                            .padding([4, 10])
                            .style(move |_, st| native_btn_style(p, st))
                            .on_press(Message::CancelPendingPowerAction),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .width(Length::Fill)
                .style(move |_| pane_style(p.error, p.border_strong))
                .into()
            });

        let middle: Element<'_, Message> = if self.modal != ActiveModal::None {
            view_modal_overlay(self, p)
        } else {
            let center_table = self.view_table(p);
            let mut main_row = Row::new().height(Length::Fill).width(Length::Fill);
            if self.sidebar_open {
                main_row = main_row.push(self.view_sidebar(p));
            }
            main_row = main_row.push(center_table);
            if self.inspector_open {
                if let Some(sel) = self.selected_task() {
                    main_row = main_row.push(self.view_inspector(p, sel));
                }
            }
            main_row.into()
        };

        let statusbar = self.view_statusbar(p);
        let mut root_col = column![toolbar].width(Length::Fill).height(Length::Fill);
        if let Some(banner) = power_banner {
            root_col = root_col.push(banner);
        }
        root_col = root_col.push(middle).push(statusbar);

        container(root_col)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| pane_style(p.workspace, p.border_hairline))
            .into()
    }

    fn selected_task(&self) -> Option<&DownloadSnapshot> {
        self.selected_id
            .as_ref()
            .and_then(|id| self.tasks.iter().find(|t| &t.id == id))
            .or_else(|| self.tasks.first())
    }

    fn filtered_tasks(&self) -> Vec<&DownloadSnapshot> {
        let q = self.search.trim().to_ascii_lowercase();
        self.tasks
            .iter()
            .filter(|t| match self.filter {
                NavFilter::All => true,
                NavFilter::Active => matches!(
                    t.status,
                    DownloadStatus::Downloading | DownloadStatus::Probing
                ),
                NavFilter::Completed => t.status == DownloadStatus::Completed,
                NavFilter::Paused => {
                    matches!(t.status, DownloadStatus::Paused | DownloadStatus::Queued)
                }
                NavFilter::Attention => matches!(
                    t.status,
                    DownloadStatus::Expired | DownloadStatus::BlockedHtml | DownloadStatus::Error
                ),
            })
            .filter(|t| {
                q.is_empty()
                    || t.filename.to_ascii_lowercase().contains(&q)
                    || t.url.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    fn active_timer_label(&self) -> String {
        let now = current_local_clock();
        if let Some(ts) = self.delay_until_epoch {
            let rem = ts.saturating_sub(now.epoch_secs);
            return format!("Timer: {}", format_duration_compact(rem));
        }
        let sch = &self.settings.schedule;
        if sch.start_enabled {
            let rem = seconds_until_next_hm(now, sch.start_hour, sch.start_minute);
            return format!("Start {}", format_duration_compact(rem));
        }
        if sch.stop_enabled {
            return format!("Stop {}", format_clock_hm(sch.stop_hour, sch.stop_minute));
        }
        "Scheduler".into()
    }

    fn view_toolbar(&self, p: Palette) -> Element<'_, Message> {
        let bw_label = if !self.settings.global_limit_enabled {
            "Limit: Off".to_string()
        } else {
            format!("Limit: {:.0} MB/s", self.settings.global_limit_mbps)
        };
        let timer_label = self.active_timer_label();
        let timer_active = self.delay_until_epoch.is_some()
            || self.settings.schedule.start_enabled
            || self.settings.schedule.stop_enabled;

        let left = row![
            button(text("Sidebar").size(12))
                .padding([4, 8])
                .style(move |_, st| ghost_btn_style(p, self.sidebar_open, st))
                .on_press(Message::ToggleSidebar),
            pd_logo_mark(22.0),
            text("PD Manager").size(13),
            button(text("+ New Download").size(12))
                .padding([5, 10])
                .style(move |_, st| primary_btn_style(p, st))
                .on_press(Message::OpenModal(ActiveModal::NewDownload)),
            button(text("Pause All").size(12))
                .padding([5, 9])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::PauseAll),
            button(text("Resume All").size(12))
                .padding([5, 9])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::ResumeAll),
            button(text(timer_label).size(12))
                .padding([5, 9])
                .style(move |_, st| ghost_btn_style(p, timer_active, st))
                .on_press(Message::OpenModal(ActiveModal::Scheduler)),
            button(text(bw_label).size(12))
                .padding([5, 9])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::CycleBandwidthCap),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let theme_label = match self.theme_mode {
            UiThemeMode::Light => "Dark",
            UiThemeMode::ObsidianDark => "Light",
        };

        let right = row![
            text_input("Search URL or filename...", &self.search)
                .on_input(Message::SearchChanged)
                .padding([4, 8])
                .width(Length::Fixed(185.0))
                .style(move |_, st| native_input_style(p, st)),
            button(text("Settings").size(12))
                .padding([5, 9])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::OpenModal(ActiveModal::Settings)),
            button(text(theme_label).size(12))
                .padding([5, 9])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::ToggleTheme),
            button(text("Inspector").size(12))
                .padding([4, 8])
                .style(move |_, st| ghost_btn_style(p, self.inspector_open, st))
                .on_press(Message::ToggleInspector),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let bar = row![left, space::horizontal(), right]
            .align_y(Alignment::Center)
            .width(Length::Fill);

        container(bar)
            .padding([6, 10])
            .width(Length::Fill)
            .style(move |_| pane_style(p.toolbar, p.border_hairline))
            .into()
    }

    fn view_sidebar(&self, p: Palette) -> Element<'_, Message> {
        let all_cnt = self.tasks.len();
        let active_cnt = self
            .tasks
            .iter()
            .filter(|t| matches!(t.status, DownloadStatus::Downloading | DownloadStatus::Probing))
            .count();
        let done_cnt = self
            .tasks
            .iter()
            .filter(|t| t.status == DownloadStatus::Completed)
            .count();
        let paused_cnt = self
            .tasks
            .iter()
            .filter(|t| matches!(t.status, DownloadStatus::Paused | DownloadStatus::Queued))
            .count();
        let attn_cnt = self
            .tasks
            .iter()
            .filter(|t| {
                matches!(
                    t.status,
                    DownloadStatus::Expired | DownloadStatus::BlockedHtml | DownloadStatus::Error
                )
            })
            .count();

        let nav_btn = |label: &'static str, cnt: usize, target: NavFilter| {
            let active = self.filter == target;
            button(
                row![text(label).size(12), space::horizontal(), text(cnt.to_string()).size(11)]
                    .width(Length::Fill),
            )
            .padding([5, 8])
            .width(Length::Fill)
            .style(move |_, st| ghost_btn_style(p, active, st))
            .on_press(Message::SelectFilter(target))
        };

        let sch = &self.settings.schedule;
        let sched_summary = if let Some(ts) = self.delay_until_epoch {
            let rem = ts.saturating_sub(current_local_clock().epoch_secs);
            format!("Queue Timer: {}", format_duration_compact(rem))
        } else if sch.start_enabled {
            format!(
                "Daily Start: {}",
                format_clock_hm(sch.start_hour, sch.start_minute)
            )
        } else {
            "Scheduler: Off".into()
        };

        let nav_col = column![
            text("DOWNLOADS").size(10).color(p.text_muted),
            nav_btn("All Downloads", all_cnt, NavFilter::All),
            nav_btn("Active", active_cnt, NavFilter::Active),
            nav_btn("Completed", done_cnt, NavFilter::Completed),
            nav_btn("Paused & Queued", paused_cnt, NavFilter::Paused),
            nav_btn("Needs Action", attn_cnt, NavFilter::Attention),
            space::vertical(),
            container(
                column![
                    text(sched_summary).size(11).color(p.accent),
                    text(if self.tray_ready {
                        format!("Tray + Bridge :{}", self.settings.bridge_port)
                    } else {
                        format!("Bridge :{}", self.settings.bridge_port)
                    })
                    .size(11)
                    .color(p.verified),
                    text(format!("Smoothing: {}", self.settings.speed_smoothing))
                        .size(10)
                        .color(p.text_muted),
                ]
                .spacing(3)
            )
            .padding(8)
            .width(Length::Fill)
            .style(move |_| card_style(p))
        ]
        .spacing(4)
        .height(Length::Fill);

        container(nav_col)
            .width(Length::Fixed(205.0))
            .height(Length::Fill)
            .padding(10)
            .style(move |_| pane_style(p.sidebar, p.border_hairline))
            .into()
    }

    fn view_table(&self, p: Palette) -> Element<'_, Message> {
        let filtered = self.filtered_tasks();
        let now_epoch = current_local_clock().epoch_secs;
        let header = container(
            row![
                text("NAME").size(11).color(p.text_muted).width(Length::FillPortion(3)),
                text("SIZE").size(11).color(p.text_muted).width(Length::Fixed(78.0)),
                text("PROGRESS").size(11).color(p.text_muted).width(Length::Fixed(145.0)),
                text("SPEED").size(11).color(p.text_muted).width(Length::Fixed(86.0)),
                text("ETA / TIME").size(11).color(p.text_muted).width(Length::Fixed(88.0)),
                text("STATUS").size(11).color(p.text_muted).width(Length::Fixed(92.0)),
                text("ACTIONS").size(11).color(p.text_muted).width(Length::Fixed(182.0)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 10])
        .width(Length::Fill)
        .style(move |_| pane_style(p.toolbar, p.border_hairline));

        let rows: Element<'_, Message> = if filtered.is_empty() {
            container(
                column![
                    pd_logo_mark(48.0),
                    text("No downloads in this view.").size(13).color(p.text_secondary),
                    button(text("+ Add Download").size(12))
                        .padding([6, 12])
                        .style(move |_, st| primary_btn_style(p, st))
                        .on_press(Message::OpenModal(ActiveModal::NewDownload)),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
        } else {
            let mut list = Column::new().spacing(2);
            for dl in filtered {
                let pct = if dl.total_bytes > 0 {
                    (dl.downloaded_bytes as f32 / dl.total_bytes as f32) * 100.0
                } else {
                    0.0
                };
                let bar_color = match dl.status {
                    DownloadStatus::Completed => p.verified,
                    DownloadStatus::Paused | DownloadStatus::Queued => p.text_muted,
                    DownloadStatus::Expired => p.warn,
                    DownloadStatus::BlockedHtml | DownloadStatus::Error => p.error,
                    _ => p.accent,
                };
                let speed_txt = if dl.status == DownloadStatus::Downloading {
                    format!("{:.1} MB/s", dl.speed_bps as f64 / 1_048_576.0)
                } else {
                    "—".into()
                };
                let time_txt = match dl.status {
                    DownloadStatus::Downloading => dl
                        .eta_secs
                        .map(format_duration_compact)
                        .unwrap_or_else(|| "—".into()),
                    DownloadStatus::Queued => {
                        if let Some(ts) = dl.scheduled_start_epoch {
                            if ts > now_epoch {
                                format!("In {}", format_duration_compact(ts - now_epoch))
                            } else {
                                "Ready".into()
                            }
                        } else {
                            "Queued".into()
                        }
                    }
                    DownloadStatus::Completed => {
                        if dl.elapsed_secs > 0 {
                            format_duration_compact(dl.elapsed_secs)
                        } else {
                            "Done".into()
                        }
                    }
                    _ => "—".into(),
                };
                let status_txt = format!("{:?}", dl.status);
                let size_txt = format_bytes_u64(dl.total_bytes);
                let is_sel = self.selected_id.as_deref() == Some(dl.id.as_str());
                let id_for_select = dl.id.clone();

                let action_btn = match dl.status {
                    DownloadStatus::Downloading | DownloadStatus::Probing => {
                        button(text("Pause").size(11))
                            .padding([3, 7])
                            .style(move |_, st| native_btn_style(p, st))
                            .on_press(Message::PauseTask(dl.id.clone()))
                    }
                    DownloadStatus::Completed => button(text("Folder").size(11))
                        .padding([3, 7])
                        .style(move |_, st| native_btn_style(p, st))
                        .on_press(Message::RevealInExplorer(dl.final_path.clone())),
                    DownloadStatus::Expired | DownloadStatus::BlockedHtml => {
                        button(text("Refresh").size(11))
                            .padding([3, 7])
                            .style(move |_, st| native_btn_style(p, st))
                            .on_press(Message::OpenRefreshModal(dl.id.clone()))
                    }
                    _ => button(text("Resume").size(11))
                        .padding([3, 7])
                        .style(move |_, st| native_btn_style(p, st))
                        .on_press(Message::ResumeTask(dl.id.clone())),
                };
                let pop_btn = button(text("Pop").size(11))
                    .padding([3, 6])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::OpenPopout(dl.id.clone()));
                let del_btn = button(text("Del").size(11))
                    .padding([3, 7])
                    .style(move |_, st| danger_btn_style(p, st))
                    .on_press(Message::RequestDelete(dl.id.clone()));

                let row_inner = row![
                    container(
                        button(
                            text(truncate_middle(&dl.filename, 36))
                                .size(12)
                                .wrapping(text::Wrapping::None),
                        )
                        .padding(0)
                        .style(move |_, st| ghost_btn_style(p, is_sel, st))
                        .on_press(Message::SelectTask(id_for_select))
                        .width(Length::Fill),
                    )
                    .width(Length::FillPortion(3))
                    .clip(true),
                    text(size_txt).size(12).color(p.text_secondary).width(Length::Fixed(78.0)),
                    row![
                        segmented_bar(pct, 24, p, bar_color, 96.0, 11.0),
                        text(format!("{pct:.0}%")).size(11).color(p.text_secondary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .width(Length::Fixed(145.0)),
                    text(speed_txt).size(12).width(Length::Fixed(86.0)),
                    text(time_txt).size(11).color(p.text_secondary).width(Length::Fixed(88.0)),
                    text(status_txt).size(11).color(bar_color).width(Length::Fixed(92.0)),
                    row![action_btn, pop_btn, del_btn].spacing(4).width(Length::Fixed(182.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center);

                list = list.push(
                    container(row_inner)
                        .padding([6, 10])
                        .width(Length::Fill)
                        .style(move |_| {
                            pane_style(
                                if is_sel { p.selected } else { p.workspace },
                                p.border_hairline,
                            )
                        }),
                );
            }
            scrollable(list).height(Length::Fill).into()
        };

        container(column![header, rows].height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_inspector(&self, p: Palette, sel: &DownloadSnapshot) -> Element<'_, Message> {
        let seg_tab = button(text("Segments").size(12))
            .padding([5, 8])
            .style(move |_, st| ghost_btn_style(p, self.inspector_tab == InspectorTab::Segments, st))
            .on_press(Message::SelectInspectorTab(InspectorTab::Segments));
        let det_tab = button(text("Details").size(12))
            .padding([5, 8])
            .style(move |_, st| ghost_btn_style(p, self.inspector_tab == InspectorTab::Details, st))
            .on_press(Message::SelectInspectorTab(InspectorTab::Details));

        let body: Element<'_, Message> = match self.inspector_tab {
            InspectorTab::Segments => {
                let mut seg_cards = Column::new().spacing(6);
                for s in &sel.segments {
                    let len = s.end_byte.saturating_sub(s.start_byte).max(1);
                    let pct = (s.downloaded_bytes as f32 / len as f32) * 100.0;
                    let col = match s.state {
                        SegmentState::Done => p.verified,
                        SegmentState::Stealing => p.accent,
                        SegmentState::Paused => p.text_muted,
                        SegmentState::Error => p.error,
                        SegmentState::Active => p.accent,
                    };
                    seg_cards = seg_cards.push(
                        container(
                            column![
                                row![
                                    text(format!("T-{}", s.id)).size(11),
                                    space::horizontal(),
                                    text(format!(
                                        "{:.0}% · {:.1} MB/s",
                                        pct,
                                        s.speed_bps as f64 / 1_048_576.0
                                    ))
                                    .size(11)
                                    .color(p.text_secondary),
                                ],
                                segmented_bar(pct, 18, p, col, 260.0, 9.0),
                            ]
                            .spacing(4),
                        )
                        .padding(8)
                        .width(Length::Fill)
                        .style(move |_| card_style(p)),
                    );
                }

                scrollable(
                    column![
                        container(
                            column![
                                text("SMOOTH THROUGHPUT (MB/s)").size(10).color(p.text_muted),
                                sparkline(self.sparkline_mbps.clone(), p, 48.0),
                            ]
                            .spacing(6),
                        )
                        .padding(10)
                        .width(Length::Fill)
                        .style(move |_| card_style(p)),
                        text(format!("WORK-STEALING THREADS ({})", sel.segments.len()))
                            .size(10)
                            .color(p.text_muted),
                        seg_cards,
                    ]
                    .spacing(10),
                )
                .into()
            }
            InspectorTab::Details => scrollable(
                column![
                    if let Some(err) = sel.error_message.as_ref().filter(|s| !s.is_empty()) {
                        Element::from(
                            container(
                                column![
                                    text("ERROR / DIAGNOSTIC").size(10).color(p.error),
                                    text(err.clone())
                                        .size(11)
                                        .wrapping(text::Wrapping::WordOrGlyph),
                                ]
                                .spacing(4),
                            )
                            .padding(8)
                            .width(Length::Fill)
                            .clip(true)
                            .style(move |_| card_style(p)),
                        )
                    } else {
                        space::horizontal().width(0).height(0).into()
                    },
                    text("URL").size(10).color(p.text_muted),
                    text(sel.url.clone())
                        .size(11)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    text("DESTINATION FILE").size(10).color(p.text_muted),
                    text(sel.final_path.clone())
                        .size(11)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    text("STAGING (.pdpart)").size(10).color(p.text_muted),
                    text(sel.staging_path.clone())
                        .size(11)
                        .wrapping(text::Wrapping::WordOrGlyph),
                    text("ELAPSED / ETA").size(10).color(p.text_muted),
                    text(format!(
                        "Elapsed: {} · ETA: {}",
                        format_duration_compact(sel.elapsed_secs),
                        sel.eta_secs
                            .map(format_duration_compact)
                            .unwrap_or_else(|| "—".into())
                    ))
                    .size(11),
                    text("SHA-256").size(10).color(p.text_muted),
                    text(
                        sel.sha256
                            .clone()
                            .unwrap_or_else(|| "Verifies at 100%".into())
                    )
                    .size(11)
                    .wrapping(text::Wrapping::WordOrGlyph),
                    row![
                        button(text("Open in Explorer").size(11))
                            .padding([5, 9])
                            .style(move |_, st| native_btn_style(p, st))
                            .on_press(Message::RevealInExplorer(sel.final_path.clone())),
                        button(text("Delete").size(11))
                            .padding([5, 9])
                            .style(move |_, st| danger_btn_style(p, st))
                            .on_press(Message::RequestDelete(sel.id.clone())),
                    ]
                    .spacing(8),
                ]
                .spacing(6),
            )
            .into(),
        };

        container(
            column![
                container(
                    text(truncate_middle(&sel.filename, 34))
                        .size(12)
                        .wrapping(text::Wrapping::None),
                )
                .width(Length::Fill)
                .clip(true),
                row![seg_tab, det_tab].spacing(6),
                body,
            ]
            .spacing(10),
        )
        .width(Length::Fixed(315.0))
        .height(Length::Fill)
        .padding(12)
        .clip(true)
        .style(move |_| pane_style(p.sidebar, p.border_hairline))
        .into()
    }

    fn view_statusbar(&self, p: Palette) -> Element<'_, Message> {
        let total_bps: u64 = self
            .tasks
            .iter()
            .filter(|t| t.status == DownloadStatus::Downloading)
            .map(|t| t.speed_bps)
            .sum();
        let active_cnt = self
            .tasks
            .iter()
            .filter(|t| t.status == DownloadStatus::Downloading)
            .count();
        let now = current_local_clock();

        let status = row![
            text(format!(
                "Total Speed: {:.2} MB/s",
                total_bps as f64 / 1_048_576.0
            ))
            .size(11),
            text("·").size(11).color(p.text_muted),
            text(format!(
                "Clock {:02}:{:02}:{:02}",
                now.hour, now.minute, now.second
            ))
            .size(11)
            .color(p.text_secondary),
            text("·").size(11).color(p.text_muted),
            text(format!(
                "Max Slots: {} · Proxy: {}",
                self.settings.max_concurrent_downloads, self.settings.proxy_mode
            ))
            .size(11)
            .color(p.text_secondary),
            space::horizontal(),
            text(
                self.status_toast
                    .clone()
                    .unwrap_or_else(|| format!("{active_cnt} active · Zero Telemetry"))
            )
            .size(11)
            .color(p.verified),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .width(Length::Fill);

        container(status)
            .padding([5, 12])
            .width(Length::Fill)
            .style(move |_| pane_style(p.toolbar, p.border_hairline))
            .into()
    }

    fn view_popout_window(&self, p: Palette, task_id: &str) -> Element<'_, Message> {
        let Some(dl) = self.tasks.iter().find(|t| t.id == task_id) else {
            return container(
                column![
                    text("Download no longer in queue").size(13),
                    button(text("Open Main Queue").size(12))
                        .padding([6, 12])
                        .style(move |_, st| primary_btn_style(p, st))
                        .on_press(Message::ShowMainWindow),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| pane_style(p.workspace, p.border_hairline))
            .into();
        };

        let pct = if dl.total_bytes > 0 {
            (dl.downloaded_bytes as f32 / dl.total_bytes as f32) * 100.0
        } else if dl.status == DownloadStatus::Completed {
            100.0
        } else {
            0.0
        };
        let bar_color = match dl.status {
            DownloadStatus::Completed => p.verified,
            DownloadStatus::Expired => p.warn,
            DownloadStatus::BlockedHtml | DownloadStatus::Error => p.error,
            DownloadStatus::Paused | DownloadStatus::Queued => p.text_muted,
            _ => p.accent,
        };
        let speed_txt = if dl.status == DownloadStatus::Downloading {
            format!("{:.1} MB/s", dl.speed_bps as f64 / 1_048_576.0)
        } else {
            format!("{:?}", dl.status)
        };
        let eta_txt = match dl.status {
            DownloadStatus::Downloading => dl
                .eta_secs
                .map(|s| format!("ETA {}", format_duration_compact(s)))
                .unwrap_or_else(|| "ETA —".into()),
            DownloadStatus::Completed => format!("Done in {}", format_duration_compact(dl.elapsed_secs)),
            _ => "Paused / Queued".into(),
        };

        let primary_act = match dl.status {
            DownloadStatus::Downloading | DownloadStatus::Probing => {
                button(text("Pause").size(12))
                    .padding([5, 11])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::PauseTask(dl.id.clone()))
            }
            DownloadStatus::Completed => button(text("Show in Explorer").size(12))
                .padding([5, 11])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::RevealInExplorer(dl.final_path.clone())),
            DownloadStatus::Expired | DownloadStatus::BlockedHtml => button(text("Refresh Link").size(12))
                .padding([5, 11])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::OpenRefreshModal(dl.id.clone())),
            _ => button(text("Resume").size(12))
                .padding([5, 11])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::ResumeTask(dl.id.clone())),
        };

        container(
            column![
                row![
                    pd_logo_mark(20.0),
                    container(
                        text(truncate_middle(&dl.filename, 34))
                            .size(13)
                            .wrapping(text::Wrapping::None),
                    )
                    .width(Length::Fill)
                    .clip(true),
                    text(format!("{pct:.1}%")).size(12).color(bar_color),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                container(
                    column![
                        row![
                            text(speed_txt).size(18),
                            space::horizontal(),
                            text(eta_txt).size(12).color(p.text_secondary),
                        ]
                        .align_y(Alignment::Center),
                        segmented_bar(pct, 24, p, bar_color, 412.0, 12.0),
                        row![
                            text(format!(
                                "{} / {}",
                                format_bytes_u64(dl.downloaded_bytes),
                                format_bytes_u64(dl.total_bytes)
                            ))
                            .size(11)
                            .color(p.text_secondary),
                            space::horizontal(),
                            text(format!("{} / {} conns", dl.connections_active, dl.connections_max))
                                .size(11)
                                .color(p.text_muted),
                        ],
                    ]
                    .spacing(8),
                )
                .padding(12)
                .width(Length::Fill)
                .style(move |_| card_style(p)),
                text("Closing this popup keeps the download running in PD Manager tray.")
                    .size(10)
                    .color(p.text_muted),
                space::vertical(),
                row![
                    primary_act,
                    space::horizontal(),
                    button(text("Open Main Queue").size(12))
                        .padding([5, 12])
                        .style(move |_, st| primary_btn_style(p, st))
                        .on_press(Message::ShowMainWindow),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| pane_style(p.workspace, p.border_hairline))
        .into()
    }
}

fn truncate_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 10 {
        return s.to_string();
    }
    let ext_chars: usize = if let Some(dot) = s.rfind('.') {
        let ext = &s[dot + 1..];
        if (1..=8).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
            ext.len() + 1
        } else {
            0
        }
    } else {
        0
    };
    let tail = (ext_chars + 6).clamp(8, max_chars / 2);
    let head = max_chars.saturating_sub(tail + 1).max(6);
    let front: String = chars.iter().take(head).collect();
    let back: String = chars[chars.len().saturating_sub(tail)..].iter().collect();
    format!("{front}\u{2026}{back}")
}

fn format_bytes_u64(bytes: u64) -> String {
    if bytes == 0 {
        return "—".into();
    }
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 1.0 {
        format!("{:.1} MB", mb)
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}
