use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, space, text, text_input, toggler,
};
use iced::{Alignment, Element, Length};
use pd_core::{
    AppSettings, ConflictPolicy, OnCompleteAction, ProxyMode, ScheduleDays, SpeedSmoothing,
};

use crate::theme::{
    card_style, danger_btn_style, ghost_btn_style, native_btn_style, native_checkbox_style,
    native_input_style, native_toggler_style, pane_style, primary_btn_style, Palette,
};
use crate::time_util::{
    current_local_clock, format_clock_hm, format_duration_compact, seconds_until_next_hm,
};
use crate::widgets::pd_logo_mark;
use crate::{ActiveModal, DeleteTarget, FolderPickTarget, Message, PdGuiApp, StartTimingMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    SaveTo,
    Connection,
    FileTypes,
    Proxy,
    Scheduler,
    BridgeCache,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 7] = [
        SettingsTab::General,
        SettingsTab::SaveTo,
        SettingsTab::Connection,
        SettingsTab::FileTypes,
        SettingsTab::Proxy,
        SettingsTab::Scheduler,
        SettingsTab::BridgeCache,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::SaveTo => "Save To & Categories",
            Self::Connection => "Connection & Speed",
            Self::FileTypes => "File Types & Guards",
            Self::Proxy => "Proxy & Network",
            Self::Scheduler => "Time & Scheduler",
            Self::BridgeCache => "Bridge & Cache",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SettingsDraft {
    pub dark_theme: bool,
    pub launch_on_startup: bool,
    pub minimize_to_tray: bool,
    pub show_completion_toast: bool,
    pub play_completion_sound: bool,
    pub confirm_delete: bool,
    pub default_delete_files_on_remove: bool,
    pub show_sidebar: bool,
    pub show_inspector: bool,

    pub default_save_dir: String,
    pub temp_staging_dir: String,
    pub auto_categorize: bool,
    pub cat_compressed: String,
    pub cat_programs: String,
    pub cat_video: String,
    pub cat_audio: String,
    pub cat_pictures: String,
    pub cat_documents: String,
    pub conflict_policy: ConflictPolicy,

    pub default_connections: String,
    pub max_concurrent_downloads: String,
    pub dynamic_segmentation: bool,
    pub enable_aimd: bool,
    pub min_split_kb: String,
    pub global_limit_enabled: bool,
    pub global_limit_mbps: String,
    pub connect_timeout_secs: String,
    pub read_timeout_secs: String,
    pub max_retries: String,
    pub retry_delay_secs: String,
    pub tls_profile: String,
    pub speed_smoothing: SpeedSmoothing,

    pub captured_extensions: String,
    pub min_capture_size_mb: String,
    pub ignored_domains: String,
    pub html_block_page_guard: bool,
    pub auto_verify_sha256: bool,

    pub proxy_mode: ProxyMode,
    pub proxy_url: String,
    pub proxy_username: String,
    pub proxy_password: String,
    pub forward_extension_headers: bool,

    pub start_enabled: bool,
    pub start_hour: String,
    pub start_minute: String,
    pub stop_enabled: bool,
    pub stop_hour: String,
    pub stop_minute: String,
    pub schedule_days: ScheduleDays,
    pub resume_paused_on_start: bool,
    pub on_complete: OnCompleteAction,

    pub bridge_port: String,
    pub ram_cache_mb: String,
    pub segment_flush_kb: String,
    pub use_ntfs_sparse: bool,
}

impl SettingsDraft {
    pub fn from_settings(s: &AppSettings) -> Self {
        Self {
            dark_theme: s.dark_theme,
            launch_on_startup: s.launch_on_startup,
            minimize_to_tray: s.minimize_to_tray,
            show_completion_toast: s.show_completion_toast,
            play_completion_sound: s.play_completion_sound,
            confirm_delete: s.confirm_delete,
            default_delete_files_on_remove: s.default_delete_files_on_remove,
            show_sidebar: s.show_sidebar,
            show_inspector: s.show_inspector,
            default_save_dir: s.default_save_dir.clone(),
            temp_staging_dir: s.temp_staging_dir.clone(),
            auto_categorize: s.auto_categorize,
            cat_compressed: s.categories.compressed.clone(),
            cat_programs: s.categories.programs.clone(),
            cat_video: s.categories.video.clone(),
            cat_audio: s.categories.audio.clone(),
            cat_pictures: s.categories.pictures.clone(),
            cat_documents: s.categories.documents.clone(),
            conflict_policy: s.conflict_policy,
            default_connections: s.default_connections.to_string(),
            max_concurrent_downloads: s.max_concurrent_downloads.to_string(),
            dynamic_segmentation: s.dynamic_segmentation,
            enable_aimd: s.enable_aimd,
            min_split_kb: s.min_split_kb.to_string(),
            global_limit_enabled: s.global_limit_enabled,
            global_limit_mbps: format!("{:.1}", s.global_limit_mbps),
            connect_timeout_secs: s.connect_timeout_secs.to_string(),
            read_timeout_secs: s.read_timeout_secs.to_string(),
            max_retries: s.max_retries.to_string(),
            retry_delay_secs: s.retry_delay_secs.to_string(),
            tls_profile: s.tls_profile.clone(),
            speed_smoothing: s.speed_smoothing,
            captured_extensions: s.captured_extensions.clone(),
            min_capture_size_mb: s.min_capture_size_mb.to_string(),
            ignored_domains: s.ignored_domains.clone(),
            html_block_page_guard: s.html_block_page_guard,
            auto_verify_sha256: s.auto_verify_sha256,
            proxy_mode: s.proxy_mode,
            proxy_url: s.proxy_url.clone(),
            proxy_username: s.proxy_username.clone(),
            proxy_password: s.proxy_password.clone(),
            forward_extension_headers: s.forward_extension_headers,
            start_enabled: s.schedule.start_enabled,
            start_hour: format!("{:02}", s.schedule.start_hour),
            start_minute: format!("{:02}", s.schedule.start_minute),
            stop_enabled: s.schedule.stop_enabled,
            stop_hour: format!("{:02}", s.schedule.stop_hour),
            stop_minute: format!("{:02}", s.schedule.stop_minute),
            schedule_days: s.schedule.days,
            resume_paused_on_start: s.schedule.resume_paused_on_start,
            on_complete: s.schedule.on_complete,
            bridge_port: s.bridge_port.to_string(),
            ram_cache_mb: s.ram_cache_mb.to_string(),
            segment_flush_kb: s.segment_flush_kb.to_string(),
            use_ntfs_sparse: s.use_ntfs_sparse,
        }
    }

    pub fn into_settings(&self, base: &AppSettings) -> AppSettings {
        let mut s = base.clone();
        s.dark_theme = self.dark_theme;
        s.launch_on_startup = self.launch_on_startup;
        s.minimize_to_tray = self.minimize_to_tray;
        s.show_completion_toast = self.show_completion_toast;
        s.play_completion_sound = self.play_completion_sound;
        s.confirm_delete = self.confirm_delete;
        s.default_delete_files_on_remove = self.default_delete_files_on_remove;
        s.show_sidebar = self.show_sidebar;
        s.show_inspector = self.show_inspector;

        s.default_save_dir = self.default_save_dir.trim().to_string();
        s.temp_staging_dir = self.temp_staging_dir.trim().to_string();
        s.auto_categorize = self.auto_categorize;
        s.categories.compressed = self.cat_compressed.trim().to_string();
        s.categories.programs = self.cat_programs.trim().to_string();
        s.categories.video = self.cat_video.trim().to_string();
        s.categories.audio = self.cat_audio.trim().to_string();
        s.categories.pictures = self.cat_pictures.trim().to_string();
        s.categories.documents = self.cat_documents.trim().to_string();
        s.conflict_policy = self.conflict_policy;

        s.default_connections = self
            .default_connections
            .trim()
            .parse::<usize>()
            .unwrap_or(base.default_connections)
            .clamp(1, 32);
        s.max_concurrent_downloads = self
            .max_concurrent_downloads
            .trim()
            .parse::<usize>()
            .unwrap_or(base.max_concurrent_downloads)
            .clamp(1, 8);
        s.dynamic_segmentation = self.dynamic_segmentation;
        s.enable_aimd = self.enable_aimd;
        s.min_split_kb = self
            .min_split_kb
            .trim()
            .parse::<u64>()
            .unwrap_or(base.min_split_kb)
            .clamp(64, 16384);
        s.global_limit_enabled = self.global_limit_enabled;
        s.global_limit_mbps = self
            .global_limit_mbps
            .trim()
            .parse::<f64>()
            .unwrap_or(base.global_limit_mbps)
            .clamp(0.1, 10_000.0);
        s.connect_timeout_secs = self
            .connect_timeout_secs
            .trim()
            .parse::<u64>()
            .unwrap_or(base.connect_timeout_secs)
            .clamp(3, 120);
        s.read_timeout_secs = self
            .read_timeout_secs
            .trim()
            .parse::<u64>()
            .unwrap_or(base.read_timeout_secs)
            .clamp(5, 300);
        s.max_retries = self
            .max_retries
            .trim()
            .parse::<u32>()
            .unwrap_or(base.max_retries)
            .min(50);
        s.retry_delay_secs = self
            .retry_delay_secs
            .trim()
            .parse::<u64>()
            .unwrap_or(base.retry_delay_secs)
            .clamp(1, 30);
        s.tls_profile = self.tls_profile.clone();
        s.speed_smoothing = self.speed_smoothing;

        s.captured_extensions = self.captured_extensions.clone();
        s.min_capture_size_mb = self
            .min_capture_size_mb
            .trim()
            .parse::<u64>()
            .unwrap_or(base.min_capture_size_mb);
        s.ignored_domains = self.ignored_domains.clone();
        s.html_block_page_guard = self.html_block_page_guard;
        s.auto_verify_sha256 = self.auto_verify_sha256;

        s.proxy_mode = self.proxy_mode;
        s.proxy_url = self.proxy_url.trim().to_string();
        s.proxy_username = self.proxy_username.trim().to_string();
        s.proxy_password = self.proxy_password.clone();
        s.forward_extension_headers = self.forward_extension_headers;

        s.schedule.start_enabled = self.start_enabled;
        s.schedule.start_hour = self
            .start_hour
            .trim()
            .parse::<u8>()
            .unwrap_or(base.schedule.start_hour)
            .min(23);
        s.schedule.start_minute = self
            .start_minute
            .trim()
            .parse::<u8>()
            .unwrap_or(base.schedule.start_minute)
            .min(59);
        s.schedule.stop_enabled = self.stop_enabled;
        s.schedule.stop_hour = self
            .stop_hour
            .trim()
            .parse::<u8>()
            .unwrap_or(base.schedule.stop_hour)
            .min(23);
        s.schedule.stop_minute = self
            .stop_minute
            .trim()
            .parse::<u8>()
            .unwrap_or(base.schedule.stop_minute)
            .min(59);
        s.schedule.days = self.schedule_days;
        s.schedule.resume_paused_on_start = self.resume_paused_on_start;
        s.schedule.on_complete = self.on_complete;

        s.bridge_port = self
            .bridge_port
            .trim()
            .parse::<u16>()
            .unwrap_or(base.bridge_port)
            .max(1024);
        s.ram_cache_mb = self
            .ram_cache_mb
            .trim()
            .parse::<usize>()
            .unwrap_or(base.ram_cache_mb)
            .clamp(4, 256);
        s.segment_flush_kb = self
            .segment_flush_kb
            .trim()
            .parse::<usize>()
            .unwrap_or(base.segment_flush_kb)
            .clamp(128, 8192);
        s.use_ntfs_sparse = self.use_ntfs_sparse;
        s
    }
}

pub fn view_modal_overlay<'a>(app: &'a PdGuiApp, p: Palette) -> Element<'a, Message> {
    let card: Element<'a, Message> = match &app.modal {
        ActiveModal::NewDownload => view_new_download_modal(app, p),
        ActiveModal::Scheduler => view_scheduler_modal(app, p),
        ActiveModal::Settings => view_settings_modal(app, p),
        ActiveModal::ConfirmDelete(target) => view_confirm_delete_modal(app, p, target),
        ActiveModal::RefreshLink {
            id,
            filename,
            url_input,
        } => view_refresh_link_modal(p, id, filename, url_input),
        ActiveModal::None => space::horizontal().into(),
    };

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn view_new_download_modal<'a>(app: &'a PdGuiApp, p: Palette) -> Element<'a, Message> {
    let timing_row = row![
        option_pill(
            "Start Now",
            app.new_timing_mode == StartTimingMode::StartNow,
            Message::NewTimingChanged(StartTimingMode::StartNow),
            p,
        ),
        option_pill(
            "Add to Queue",
            app.new_timing_mode == StartTimingMode::QueueLater,
            Message::NewTimingChanged(StartTimingMode::QueueLater),
            p,
        ),
        option_pill(
            "Start After Delay",
            app.new_timing_mode == StartTimingMode::DelayMinutes,
            Message::NewTimingChanged(StartTimingMode::DelayMinutes),
            p,
        ),
    ]
    .spacing(6);

    let tls_row = row![
        option_pill(
            "Chrome",
            app.new_tls_profile == "chrome",
            Message::NewTlsChanged("chrome".into()),
            p,
        ),
        option_pill(
            "Edge",
            app.new_tls_profile == "edge",
            Message::NewTlsChanged("edge".into()),
            p,
        ),
        option_pill(
            "Firefox",
            app.new_tls_profile == "firefox",
            Message::NewTlsChanged("firefox".into()),
            p,
        ),
        option_pill(
            "Safari",
            app.new_tls_profile == "safari",
            Message::NewTlsChanged("safari".into()),
            p,
        ),
    ]
    .spacing(6);

    let mut content = column![
        row![
            pd_logo_mark(20.0),
            text("New Download").size(15),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        field_label("Download URL", p),
        text_input("https://example.com/archive.zip", &app.new_url)
            .on_input(Message::NewUrlChanged)
            .padding(7)
            .style(move |_, st| native_input_style(p, st)),
        row![
            column![
                field_label("Save As Filename (optional)", p),
                text_input("Auto-detect from headers/URL", &app.new_filename)
                    .on_input(Message::NewFilenameChanged)
                    .padding(7)
                    .style(move |_, st| native_input_style(p, st)),
            ]
            .spacing(4)
            .width(Length::FillPortion(2)),
            column![
                field_label("Connections (1-32)", p),
                text_input("16", &app.new_conns)
                    .on_input(Message::NewConnsChanged)
                    .padding(7)
                    .style(move |_, st| native_input_style(p, st)),
            ]
            .spacing(4)
            .width(Length::FillPortion(1)),
        ]
        .spacing(8),
        field_label("Destination Folder (leave default category routing enabled unless overriding for this file)", p),
        row![
            text_input("Save directory", &app.new_folder)
                .on_input(Message::NewFolderChanged)
                .padding(7)
                .width(Length::Fill)
                .style(move |_, st| native_input_style(p, st)),
            button(text("Folder...").size(12))
                .padding([7, 12])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::PickFolder(FolderPickTarget::NewDownloadDir)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        checkbox(app.new_auto_categorize)
            .label("Auto-sort into IDM folders (Compressed, Pictures, Video, Music, Documents, Programs)")
            .text_size(12)
            .style(move |_, st| native_checkbox_style(p, st))
            .on_toggle(Message::NewAutoCategorizeToggled),
        field_label("TLS / Browser Emulation Profile", p),
        tls_row,
        field_label("Schedule / Start Mode", p),
        timing_row,
    ]
    .spacing(8);

    if app.new_timing_mode == StartTimingMode::DelayMinutes {
        content = content.push(
            row![
                text("Start delay (minutes):").size(12),
                text_input("5", &app.new_delay_mins)
                    .on_input(Message::NewDelayMinsChanged)
                    .padding(6)
                    .width(Length::Fixed(72.0))
                    .style(move |_, st| native_input_style(p, st)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    content = content
        .push(field_label("Expected SHA-256 Checksum (optional)", p))
        .push(
            text_input("Leave empty to compute checksum automatically", &app.new_sha256)
                .on_input(Message::NewShaChanged)
                .padding(7)
                .style(move |_, st| native_input_style(p, st)),
        )
        .push(
            row![
                space::horizontal(),
                button(text("Cancel").size(12))
                    .padding([6, 12])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::OpenModal(ActiveModal::None)),
                button(
                    text(match app.new_timing_mode {
                        StartTimingMode::StartNow => "Start Download",
                        StartTimingMode::QueueLater => "Add to Queue",
                        StartTimingMode::DelayMinutes => "Schedule Download",
                    })
                    .size(12),
                )
                .padding([6, 14])
                .style(move |_, st| primary_btn_style(p, st))
                .on_press(Message::SubmitNewDownload),
            ]
            .spacing(8),
        );

    container(content)
        .width(Length::Fixed(540.0))
        .padding(18)
        .style(move |_| card_style(p))
        .into()
}

fn view_confirm_delete_modal<'a>(
    app: &'a PdGuiApp,
    p: Palette,
    target: &'a DeleteTarget,
) -> Element<'a, Message> {
    let delete_btn = button(text("Delete From List & Disk").size(12))
        .padding([6, 12])
        .style(move |_, st| danger_btn_style(p, st))
        .on_press(Message::ConfirmDelete {
            id: target.id.clone(),
            delete_from_disk: true,
        });

    let remove_only_btn = button(text("Remove Entry Only").size(12))
        .padding([6, 12])
        .style(move |_, st| native_btn_style(p, st))
        .on_press(Message::ConfirmDelete {
            id: target.id.clone(),
            delete_from_disk: false,
        });

    let confirm_primary = if app.delete_from_disk_checked {
        button(text("Confirm Delete").size(12))
            .padding([6, 12])
            .style(move |_, st| danger_btn_style(p, st))
            .on_press(Message::ConfirmDelete {
                id: target.id.clone(),
                delete_from_disk: true,
            })
    } else {
        button(text("Confirm Remove").size(12))
            .padding([6, 12])
            .style(move |_, st| primary_btn_style(p, st))
            .on_press(Message::ConfirmDelete {
                id: target.id.clone(),
                delete_from_disk: false,
            })
    };

    container(
        column![
            text("Delete Download").size(15),
            text(format!("File: {}", target.filename))
                .size(13)
                .wrapping(text::Wrapping::WordOrGlyph),
            text(format!("Disk location: {}", target.final_path))
                .size(11)
                .color(p.text_secondary)
                .wrapping(text::Wrapping::WordOrGlyph),
            if target.staging_path != target.final_path {
                text(format!("Staging file: {}", target.staging_path))
                    .size(11)
                    .color(p.text_muted)
                    .wrapping(text::Wrapping::WordOrGlyph)
            } else {
                text("Removes completed file from File Explorer when checked below.")
                    .size(11)
                    .color(p.text_muted)
            },
            rule::horizontal(1),
            checkbox(app.delete_from_disk_checked)
                .label("Also permanently delete downloaded / .pdpart file from computer (File Explorer)")
                .text_size(12)
                .style(move |_, st| native_checkbox_style(p, st))
                .on_toggle(Message::ToggleDeleteFromDiskChecked),
            row![
                remove_only_btn,
                delete_btn,
                space::horizontal(),
                button(text("Cancel").size(12))
                    .padding([6, 10])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::OpenModal(ActiveModal::None)),
                confirm_primary,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(580.0))
    .padding(18)
    .style(move |_| card_style(p))
    .into()
}

fn view_refresh_link_modal<'a>(
    p: Palette,
    id: &'a str,
    filename: &'a str,
    url_input: &'a str,
) -> Element<'a, Message> {
    let tid = id.to_string();
    container(
        column![
            text(format!("Refresh Expired Link — {filename}"))
                .size(15)
                .wrapping(text::Wrapping::WordOrGlyph),
            text("Paste a fresh signed URL below. Already downloaded segments in .pdpart are preserved.")
                .size(12)
                .color(p.text_secondary),
            text_input("https://...", url_input)
                .on_input(Message::RefreshUrlChanged)
                .padding(7)
                .style(move |_, st| native_input_style(p, st)),
            row![
                space::horizontal(),
                button(text("Cancel").size(12))
                    .padding([6, 12])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::OpenModal(ActiveModal::None)),
                button(text("Resume With New URL").size(12))
                    .padding([6, 14])
                    .style(move |_, st| primary_btn_style(p, st))
                    .on_press(Message::SubmitRefreshLink(tid)),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(520.0))
    .padding(18)
    .style(move |_| card_style(p))
    .into()
}

fn view_scheduler_modal<'a>(app: &'a PdGuiApp, p: Palette) -> Element<'a, Message> {
    let now = current_local_clock();
    let clock_str = format!(
        "Local System Clock: {:02}:{:02}:{:02}",
        now.hour, now.minute, now.second
    );

    let countdown_banner = if let Some(target_ts) = app.delay_until_epoch {
        let rem = target_ts.saturating_sub(now.epoch_secs);
        format!("Countdown active: Queue starts in {}", format_duration_compact(rem))
    } else if app.settings.schedule.start_enabled {
        let rem = seconds_until_next_hm(
            now,
            app.settings.schedule.start_hour,
            app.settings.schedule.start_minute,
        );
        format!(
            "Scheduled daily start at {} (in {})",
            format_clock_hm(
                app.settings.schedule.start_hour,
                app.settings.schedule.start_minute
            ),
            format_duration_compact(rem)
        )
    } else {
        "No active countdown timer set.".into()
    };

    let d = &app.draft;

    container(
        column![
            row![
                pd_logo_mark(20.0),
                text("Time & Download Scheduler").size(15),
                space::horizontal(),
                text(clock_str).size(12).color(p.text_secondary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            container(text(countdown_banner).size(12).color(p.accent))
                .padding(8)
                .width(Length::Fill)
                .style(move |_| pane_style(p.accent_subtle, p.border_hairline)),
            text("QUICK QUEUE COUNTDOWN TIMER").size(10).color(p.text_muted),
            row![
                button(text("Start in 5m").size(11))
                    .padding([5, 9])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::StartDelayTimer(5)),
                button(text("15m").size(11))
                    .padding([5, 9])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::StartDelayTimer(15)),
                button(text("30m").size(11))
                    .padding([5, 9])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::StartDelayTimer(30)),
                button(text("1h").size(11))
                    .padding([5, 9])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::StartDelayTimer(60)),
                text_input("mins", &app.delay_minutes_input)
                    .on_input(Message::DelayMinutesInputChanged)
                    .padding([4, 6])
                    .width(Length::Fixed(58.0))
                    .style(move |_, st| native_input_style(p, st)),
                button(text("Set").size(11))
                    .padding([5, 10])
                    .style(move |_, st| primary_btn_style(p, st))
                    .on_press(Message::ApplyCustomDelayTimer),
                space::horizontal(),
                button(text("Clear Timer").size(11))
                    .padding([5, 9])
                    .style(move |_, st| ghost_btn_style(p, false, st))
                    .on_press(Message::ClearDelayTimer),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            rule::horizontal(1),
            view_schedule_fields(d, p),
            row![
                space::horizontal(),
                button(text("Cancel").size(12))
                    .padding([6, 12])
                    .style(move |_, st| native_btn_style(p, st))
                    .on_press(Message::CancelSettings),
                button(text("Save Schedule").size(12))
                    .padding([6, 14])
                    .style(move |_, st| primary_btn_style(p, st))
                    .on_press(Message::SaveSettings),
            ]
            .spacing(8),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(620.0))
    .padding(18)
    .style(move |_| card_style(p))
    .into()
}

fn view_schedule_fields<'a>(d: &'a SettingsDraft, p: Palette) -> Element<'a, Message> {
    let day_pills = row![
        option_pill(
            "Every Day",
            d.schedule_days == ScheduleDays::EveryDay,
            Message::DraftScheduleDays(ScheduleDays::EveryDay),
            p,
        ),
        option_pill(
            "Weekdays",
            d.schedule_days == ScheduleDays::Weekdays,
            Message::DraftScheduleDays(ScheduleDays::Weekdays),
            p,
        ),
        option_pill(
            "Weekends",
            d.schedule_days == ScheduleDays::Weekends,
            Message::DraftScheduleDays(ScheduleDays::Weekends),
            p,
        ),
    ]
    .spacing(6);

    let completion_pills = column![
        row![
            option_pill(
                "Do Nothing",
                d.on_complete == OnCompleteAction::DoNothing,
                Message::DraftOnComplete(OnCompleteAction::DoNothing),
                p,
            ),
            option_pill(
                "Pause Queue",
                d.on_complete == OnCompleteAction::PauseAll,
                Message::DraftOnComplete(OnCompleteAction::PauseAll),
                p,
            ),
            option_pill(
                "Exit App",
                d.on_complete == OnCompleteAction::ExitApp,
                Message::DraftOnComplete(OnCompleteAction::ExitApp),
                p,
            ),
        ]
        .spacing(6),
        row![
            option_pill(
                "Sleep Windows",
                d.on_complete == OnCompleteAction::SleepPc,
                Message::DraftOnComplete(OnCompleteAction::SleepPc),
                p,
            ),
            option_pill(
                "Shutdown PC (30s countdown)",
                d.on_complete == OnCompleteAction::ShutdownPc,
                Message::DraftOnComplete(OnCompleteAction::ShutdownPc),
                p,
            ),
        ]
        .spacing(6),
    ]
    .spacing(6);

    column![
        row![
            toggler(d.start_enabled)
                .label("Auto-Start Queued Downloads at Time (24h HH:MM)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftStartEnabled),
            space::horizontal(),
            text_input("02", &d.start_hour)
                .on_input(Message::DraftStartHour)
                .padding(5)
                .width(Length::Fixed(42.0))
                .style(move |_, st| native_input_style(p, st)),
            text(":").size(13),
            text_input("00", &d.start_minute)
                .on_input(Message::DraftStartMinute)
                .padding(5)
                .width(Length::Fixed(42.0))
                .style(move |_, st| native_input_style(p, st)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            toggler(d.stop_enabled)
                .label("Auto-Stop Active Downloads at Time (24h HH:MM)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftStopEnabled),
            space::horizontal(),
            text_input("06", &d.stop_hour)
                .on_input(Message::DraftStopHour)
                .padding(5)
                .width(Length::Fixed(42.0))
                .style(move |_, st| native_input_style(p, st)),
            text(":").size(13),
            text_input("00", &d.stop_minute)
                .on_input(Message::DraftStopMinute)
                .padding(5)
                .width(Length::Fixed(42.0))
                .style(move |_, st| native_input_style(p, st)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        checkbox(d.resume_paused_on_start)
            .label("Also resume paused downloads when schedule starts")
            .text_size(12)
            .style(move |_, st| native_checkbox_style(p, st))
            .on_toggle(Message::DraftResumePausedOnStart),
        row![
            text("Max simultaneous queue slots (1-8):").size(12),
            space::horizontal(),
            text_input("3", &d.max_concurrent_downloads)
                .on_input(Message::DraftMaxConcurrent)
                .padding(5)
                .width(Length::Fixed(54.0))
                .style(move |_, st| native_input_style(p, st)),
        ]
        .align_y(Alignment::Center),
        field_label("Active Days", p),
        day_pills,
        field_label("When All Scheduled Downloads Complete", p),
        completion_pills,
    ]
    .spacing(9)
    .into()
}

fn view_settings_modal<'a>(app: &'a PdGuiApp, p: Palette) -> Element<'a, Message> {
    let mut tab_nav = column![
        row![pd_logo_mark(20.0), text("Options & Settings").size(13)]
            .spacing(8)
            .align_y(Alignment::Center),
        rule::horizontal(1),
    ]
    .spacing(6)
    .width(Length::Fixed(185.0));

    for tab in SettingsTab::ALL {
        let active = app.settings_tab == tab;
        tab_nav = tab_nav.push(
            button(text(tab.label()).size(12))
                .padding([7, 10])
                .width(Length::Fill)
                .style(move |_, st| ghost_btn_style(p, active, st))
                .on_press(Message::SelectSettingsTab(tab)),
        );
    }

    let d = &app.draft;
    let body: Element<'a, Message> = match app.settings_tab {
        SettingsTab::General => column![
            text("General & Appearance").size(14),
            toggler(d.dark_theme)
                .label("Use Obsidian Dark Theme (unchecked = Native Light)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftDarkTheme),
            toggler(d.launch_on_startup)
                .label("Launch PD Manager automatically at Windows startup (HKCU Run)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftLaunchOnStartup),
            toggler(d.minimize_to_tray)
                .label("Minimize / keep background bridge alive in System Tray")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftMinimizeToTray),
            toggler(d.show_completion_toast)
                .label("Show status banner notifications when downloads finish")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftShowToast),
            toggler(d.play_completion_sound)
                .label("Play system notification chime when download completes")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftPlaySound),
            rule::horizontal(1),
            text("File Deletion & Interface Defaults").size(13),
            toggler(d.confirm_delete)
                .label("Ask confirmation before deleting downloads")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftConfirmDelete),
            toggler(d.default_delete_files_on_remove)
                .label("Default to deleting files from File Explorer / disk on Delete")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftDefaultDeleteFiles),
            toggler(d.show_sidebar)
                .label("Show left Categories sidebar on launch")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftShowSidebar),
            toggler(d.show_inspector)
                .label("Show right Segment Inspector pane on launch")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftShowInspector),
        ]
        .spacing(10)
        .into(),

        SettingsTab::SaveTo => column![
            text("Save To Folders & IDM-Style Lazy Categorization").size(14),
            field_label("Default Download Folder", p),
            folder_picker_row(&d.default_save_dir, "C:\\Users\\...\\Downloads", Message::DraftDefaultSaveDir, FolderPickTarget::DefaultSaveDir, p),
            field_label("Temporary Staging (.pdpart) Folder (leave empty = alongside final file)", p),
            folder_picker_row(&d.temp_staging_dir, "Optional fast SSD / scratch directory", Message::DraftTempStagingDir, FolderPickTarget::TempStagingDir, p),
            toggler(d.auto_categorize)
                .label("Auto-route & create Category folders lazily when first downloaded (Pictures, Documents, Video, Music, Compressed)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftAutoCategorize),
            field_label("Pictures (.jpg, .png, .webp, .gif, .svg, .avif)", p),
            folder_picker_row(&d.cat_pictures, "", Message::DraftCatPictures, FolderPickTarget::CatPictures, p),
            field_label("Compressed (.zip, .rar, .7z, .tar, .gz)", p),
            folder_picker_row(&d.cat_compressed, "", Message::DraftCatCompressed, FolderPickTarget::CatCompressed, p),
            field_label("Documents (.pdf, .docx, .xlsx, .txt)", p),
            folder_picker_row(&d.cat_documents, "", Message::DraftCatDocuments, FolderPickTarget::CatDocuments, p),
            field_label("Video (.mp4, .mkv, .webm, .mov)", p),
            folder_picker_row(&d.cat_video, "", Message::DraftCatVideo, FolderPickTarget::CatVideo, p),
            field_label("Music / Audio (.mp3, .flac, .wav, .aac)", p),
            folder_picker_row(&d.cat_audio, "", Message::DraftCatAudio, FolderPickTarget::CatAudio, p),
            field_label("Programs & Installers (.exe, .msi, .iso, .dmg)", p),
            folder_picker_row(&d.cat_programs, "", Message::DraftCatPrograms, FolderPickTarget::CatPrograms, p),
            field_label("When Destination File Already Exists", p),
            row![
                option_pill(
                    "Auto-Rename file (1)",
                    d.conflict_policy == ConflictPolicy::AutoRename,
                    Message::DraftConflictPolicy(ConflictPolicy::AutoRename),
                    p,
                ),
                option_pill(
                    "Overwrite",
                    d.conflict_policy == ConflictPolicy::Overwrite,
                    Message::DraftConflictPolicy(ConflictPolicy::Overwrite),
                    p,
                ),
                option_pill(
                    "Skip",
                    d.conflict_policy == ConflictPolicy::Skip,
                    Message::DraftConflictPolicy(ConflictPolicy::Skip),
                    p,
                ),
            ]
            .spacing(6),
        ]
        .spacing(8)
        .into(),

        SettingsTab::Connection => column![
            text("Connections, Speed Consistency & Retries").size(14),
            row![
                column![
                    field_label("Default Connections / File (1-32)", p),
                    text_input("16", &d.default_connections)
                        .on_input(Message::DraftDefaultConns)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Max Concurrent Downloads (1-8)", p),
                    text_input("3", &d.max_concurrent_downloads)
                        .on_input(Message::DraftMaxConcurrent)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Min Segment Split (KB)", p),
                    text_input("256", &d.min_split_kb)
                        .on_input(Message::DraftMinSplitKb)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(8),
            toggler(d.dynamic_segmentation)
                .label("Dynamic Segmentation & Proportional Tail Work-Stealing")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftDynamicSeg),
            toggler(d.enable_aimd)
                .label("Enable AIMD Congestion Control (backs off cleanly on 429/503)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftEnableAimd),
            field_label("Speed Meter Smoothing (Fixes Visual Speed Spikes/Drops)", p),
            row![
                option_pill(
                    "Instant (0.5s)",
                    d.speed_smoothing == SpeedSmoothing::Instant,
                    Message::DraftSpeedSmoothing(SpeedSmoothing::Instant),
                    p,
                ),
                option_pill(
                    "Balanced (1.5s)",
                    d.speed_smoothing == SpeedSmoothing::Balanced,
                    Message::DraftSpeedSmoothing(SpeedSmoothing::Balanced),
                    p,
                ),
                option_pill(
                    "Consistent (3.0s)",
                    d.speed_smoothing == SpeedSmoothing::UltraSmooth,
                    Message::DraftSpeedSmoothing(SpeedSmoothing::UltraSmooth),
                    p,
                ),
            ]
            .spacing(6),
            row![
                toggler(d.global_limit_enabled)
                    .label("Enable Global Speed Limiter (MB/s):")
                    .text_size(12)
                    .style(move |_, st| native_toggler_style(p, st))
                    .on_toggle(Message::DraftLimitEnabled),
                space::horizontal(),
                text_input("25.0", &d.global_limit_mbps)
                    .on_input(Message::DraftLimitMbps)
                    .padding(6)
                    .width(Length::Fixed(90.0))
                    .style(move |_, st| native_input_style(p, st)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                column![
                    field_label("Connect Timeout (s)", p),
                    text_input("15", &d.connect_timeout_secs)
                        .on_input(Message::DraftConnectTimeout)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Stall / Read Timeout (s)", p),
                    text_input("20", &d.read_timeout_secs)
                        .on_input(Message::DraftReadTimeout)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Auto-Retries / Segment", p),
                    text_input("8", &d.max_retries)
                        .on_input(Message::DraftMaxRetries)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Retry Delay (s)", p),
                    text_input("2", &d.retry_delay_secs)
                        .on_input(Message::DraftRetryDelay)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(8),
            field_label("Default TLS / Browser Fingerprint", p),
            row![
                option_pill("Chrome 147", d.tls_profile == "chrome", Message::DraftTlsProfile("chrome".into()), p),
                option_pill("Edge 147", d.tls_profile == "edge", Message::DraftTlsProfile("edge".into()), p),
                option_pill("Firefox 149", d.tls_profile == "firefox", Message::DraftTlsProfile("firefox".into()), p),
                option_pill("Safari 26.4", d.tls_profile == "safari", Message::DraftTlsProfile("safari".into()), p),
            ]
            .spacing(6),
        ]
        .spacing(9)
        .into(),

        SettingsTab::FileTypes => column![
            text("File Types, Browser Capture & Protection").size(14),
            field_label("Automatically Capture These File Extensions (space-separated)", p),
            text_input("ZIP RAR 7Z EXE MSI ISO MP4 ...", &d.captured_extensions)
                .on_input(Message::DraftCapturedExts)
                .padding(6)
                .style(move |_, st| native_input_style(p, st)),
            row![
                text("Minimum size threshold for browser auto-capture (MB, 0 = all):").size(12),
                space::horizontal(),
                text_input("0", &d.min_capture_size_mb)
                    .on_input(Message::DraftMinCaptureMb)
                    .padding(6)
                    .width(Length::Fixed(70.0))
                    .style(move |_, st| native_input_style(p, st)),
            ]
            .align_y(Alignment::Center),
            field_label("Bypass / Ignore Sites & Domains (comma-separated)", p),
            text_input("localhost, 127.0.0.1, internal.corp", &d.ignored_domains)
                .on_input(Message::DraftIgnoredDomains)
                .padding(6)
                .style(move |_, st| native_input_style(p, st)),
            rule::horizontal(1),
            toggler(d.html_block_page_guard)
                .label("HTML Block-Page Guard (abort if Cloudflare/WAF returns HTML for a binary file)")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftHtmlGuard),
            toggler(d.auto_verify_sha256)
                .label("Compute SHA-256 checksum automatically upon download completion")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftAutoSha256),
        ]
        .spacing(10)
        .into(),

        SettingsTab::Proxy => column![
            text("Proxy & HTTP/Auth Configuration").size(14),
            field_label("Proxy Mode", p),
            row![
                option_pill("Direct (No Proxy)", d.proxy_mode == ProxyMode::Direct, Message::DraftProxyMode(ProxyMode::Direct), p),
                option_pill("System / Env Proxy", d.proxy_mode == ProxyMode::System, Message::DraftProxyMode(ProxyMode::System), p),
                option_pill("Manual Proxy", d.proxy_mode == ProxyMode::Manual, Message::DraftProxyMode(ProxyMode::Manual), p),
            ]
            .spacing(6),
            field_label("Manual Proxy Address (HTTP / HTTPS / SOCKS5 URL)", p),
            text_input("http://127.0.0.1:8080 or socks5://127.0.0.1:1080", &d.proxy_url)
                .on_input(Message::DraftProxyUrl)
                .padding(6)
                .style(move |_, st| native_input_style(p, st)),
            row![
                column![
                    field_label("Proxy Username (optional)", p),
                    text_input("", &d.proxy_username)
                        .on_input(Message::DraftProxyUser)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Proxy Password (optional)", p),
                    text_input("", &d.proxy_password)
                        .secure(true)
                        .on_input(Message::DraftProxyPass)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(8),
            rule::horizontal(1),
            toggler(d.forward_extension_headers)
                .label("Allow authenticated Cookie / Referer / Authorization handoff from Chrome extension")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftForwardHeaders),
        ]
        .spacing(10)
        .into(),

        SettingsTab::Scheduler => column![
            text("Time & Queue Scheduler Settings").size(14),
            view_schedule_fields(d, p),
        ]
        .spacing(8)
        .into(),

        SettingsTab::BridgeCache => column![
            text("Storage Engine, RAM Write Coalescer & Browser Bridge").size(14),
            row![
                column![
                    field_label("RAM Write Cache (MB)", p),
                    text_input("32", &d.ram_cache_mb)
                        .on_input(Message::DraftRamCacheMb)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Segment Flush Chunk (KB)", p),
                    text_input("1024", &d.segment_flush_kb)
                        .on_input(Message::DraftFlushKb)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
                column![
                    field_label("Local Bridge Port (restart)", p),
                    text_input("17420", &d.bridge_port)
                        .on_input(Message::DraftBridgePort)
                        .padding(6)
                        .style(move |_, st| native_input_style(p, st)),
                ]
                .spacing(4)
                .width(Length::Fill),
            ]
            .spacing(8),
            toggler(d.use_ntfs_sparse)
                .label("Enable Windows NTFS FSCTL_SET_SPARSE for instant zero-stall range allocation")
                .text_size(12)
                .style(move |_, st| native_toggler_style(p, st))
                .on_toggle(Message::DraftNtfsSparse),
            rule::horizontal(1),
            field_label("Chrome / Edge Extension Native Messaging", p),
            row![
                text(format!(
                    "Built-in Extension ID: {}",
                    crate::time_util::DEFAULT_EXTENSION_ID
                ))
                .size(11)
                .color(p.text_secondary),
                space::horizontal(),
                button(text("Register Chrome & Edge Host").size(11))
                    .padding([5, 10])
                    .style(move |_, st| primary_btn_style(p, st))
                    .on_press(Message::RegisterNativeHost),
            ]
            .align_y(Alignment::Center),
            field_label("Authenticated Localhost Bridge Token", p),
            container(text(app.bridge_token.clone()).size(11))
                .padding(8)
                .width(Length::Fill)
                .style(move |_| pane_style(p.sidebar, p.border_hairline)),
            text(format!(
                "Settings file: {}",
                app.data_dir.join("settings.json").display()
            ))
            .size(11)
            .color(p.text_muted),
        ]
        .spacing(10)
        .into(),
    };

    let modal_box = column![
        row![
            tab_nav,
            container(scrollable(container(body).padding([4, 10])).height(Length::Fixed(430.0)))
                .width(Length::Fill),
        ]
        .spacing(14),
        rule::horizontal(1),
        row![
            button(text("Reset Defaults").size(12))
                .padding([6, 12])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::ResetSettingsToDefaults),
            space::horizontal(),
            button(text("Cancel").size(12))
                .padding([6, 12])
                .style(move |_, st| native_btn_style(p, st))
                .on_press(Message::CancelSettings),
            button(text("Save & Apply").size(12))
                .padding([6, 16])
                .style(move |_, st| primary_btn_style(p, st))
                .on_press(Message::SaveSettings),
        ]
        .spacing(8),
    ]
    .spacing(12);

    container(modal_box)
        .width(Length::Fixed(800.0))
        .padding(18)
        .style(move |_| card_style(p))
        .into()
}

fn field_label<'a>(label: &'a str, p: Palette) -> Element<'a, Message> {
    text(label).size(11).color(p.text_muted).into()
}

fn folder_picker_row<'a, F>(
    val: &'a str,
    placeholder: &'a str,
    on_input: F,
    target: FolderPickTarget,
    p: Palette,
) -> Element<'a, Message>
where
    F: Fn(String) -> Message + 'static,
{
    row![
        text_input(placeholder, val)
            .on_input(on_input)
            .padding(6)
            .width(Length::Fill)
            .style(move |_, st| native_input_style(p, st)),
        button(text("Folder...").size(11))
            .padding([6, 10])
            .style(move |_, st| native_btn_style(p, st))
            .on_press(Message::PickFolder(target)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn option_pill<'a>(
    label: &'a str,
    selected: bool,
    msg: Message,
    p: Palette,
) -> Element<'a, Message> {
    button(text(label).size(11))
        .padding([5, 9])
        .style(move |_, st| {
            if selected {
                primary_btn_style(p, st)
            } else {
                native_btn_style(p, st)
            }
        })
        .on_press(msg)
        .into()
}
