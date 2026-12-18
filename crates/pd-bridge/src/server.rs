use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use axum::body::Body;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, Query, State, WebSocketUpgrade};
use axum::http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use pd_core::{AppSettings, CategoryFolders, DownloadEngine};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use crate::auth::{constant_time_eq, is_allowed_origin};
use crate::protocol::{BridgeCommand, BridgeReply};

#[derive(Clone)]
pub struct BridgeState {
    pub engine: Arc<DownloadEngine>,
    pub token: String,
    pub default_save_dir: PathBuf,
    pub settings_path: Option<PathBuf>,
    pub bridge_port: u16,
    pub show_main_tx: Option<mpsc::UnboundedSender<()>>,
}

impl BridgeState {
    pub fn new(engine: Arc<DownloadEngine>, token: String, default_save_dir: PathBuf) -> Self {
        Self {
            engine,
            token,
            default_save_dir,
            settings_path: None,
            bridge_port: 17420,
            show_main_tx: None,
        }
    }
}

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
}

#[derive(Serialize)]
struct HealthResponse {
    ok: bool,
    app: &'static str,
    version: &'static str,
}

fn check_auth(headers: &HeaderMap, expected_token: &str) -> bool {
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if !is_allowed_origin(origin) {
        return false;
    }
    let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let Some(bearer) = auth.strip_prefix("Bearer ") else {
        return false;
    };
    constant_time_eq(bearer.trim(), expected_token)
}

async fn extension_cors_middleware(req: Request<Body>, next: Next) -> Response {
    let origin_opt = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    if let Some(ref orig) = origin_opt {
        if !is_allowed_origin(Some(orig)) {
            return StatusCode::FORBIDDEN.into_response();
        }
    }

    if req.method() == Method::OPTIONS {
        let mut res = StatusCode::NO_CONTENT.into_response();
        if let Some(ref orig) = origin_opt {
            if let Ok(val) = HeaderValue::from_str(orig) {
                let h = res.headers_mut();
                h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, val);
                h.insert(
                    header::ACCESS_CONTROL_ALLOW_METHODS,
                    HeaderValue::from_static("GET, POST, DELETE, OPTIONS"),
                );
                h.insert(
                    header::ACCESS_CONTROL_ALLOW_HEADERS,
                    HeaderValue::from_static("Authorization, Content-Type"),
                );
                h.insert(header::VARY, HeaderValue::from_static("Origin"));
            }
        }
        return res;
    }

    let mut res = next.run(req).await;
    if let Some(ref orig) = origin_opt {
        if let Ok(val) = HeaderValue::from_str(orig) {
            let h = res.headers_mut();
            h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, val);
            h.insert(header::VARY, HeaderValue::from_static("Origin"));
        }
    }
    res
}

pub fn build_router(state: BridgeState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/api/tasks", get(list_tasks_handler))
        .route("/api/downloads", post(enqueue_handler))
        .route("/api/probe", post(probe_handler))
        .route("/api/inspect-zip", post(inspect_zip_handler))
        .route("/api/extract-zip-entries", post(extract_zip_handler))
        .route("/api/bandwidth", post(bandwidth_handler))
        .route("/api/settings", get(settings_handler))
        .route("/api/ui/show-main", post(show_main_handler))
        .route("/api/ui/pick-folder", post(pick_folder_handler))
        .route("/api/tasks/{id}/pause", post(pause_handler))
        .route("/api/tasks/{id}/resume", post(resume_handler))
        .route("/api/tasks/{id}/refresh", post(refresh_handler))
        .route("/api/tasks/{id}/reveal", post(reveal_handler))
        .route("/api/tasks/{id}/open", post(open_handler))
        .route("/api/tasks/{id}", delete(delete_handler))
        .route("/ws", get(ws_handler))
        .layer(middleware::from_fn(extension_cors_middleware))
        .with_state(state)
}

/// Binds strictly to `127.0.0.1:<port>` and serves the authenticated REST + WebSocket bridge.
pub async fn start_bridge_server(
    state: BridgeState,
    port: u16,
) -> std::io::Result<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;
    let router = build_router(state);
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    Ok((local_addr, handle))
}

async fn health_handler() -> Json<HealthResponse> {
    Json(HealthResponse {
        ok: true,
        app: "pd-manager",
        version: env!("CARGO_PKG_VERSION"),
    })
}

async fn list_tasks_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(BridgeReply::Error {
                message: "Unauthorized".into(),
            }),
        )
            .into_response();
    }
    let tasks = state.engine.list_snapshots().await;
    Json(BridgeReply::TaskList { tasks }).into_response()
}

fn load_effective_settings(state: &BridgeState) -> AppSettings {
    if let Some(ref p) = state.settings_path {
        AppSettings::load_or_default(p)
    } else {
        AppSettings::default()
    }
}

fn resolve_save_dir(
    state: &BridgeState,
    explicit_dir: Option<&str>,
    custom_folder: bool,
    filename_hint: Option<&str>,
    url: &str,
) -> (PathBuf, bool) {
    let settings = load_effective_settings(state);
    if custom_folder {
        if let Some(dir) = explicit_dir.map(str::trim).filter(|s| !s.is_empty()) {
            return (PathBuf::from(dir), false);
        }
    }
    if settings.auto_categorize {
        let probe_name = filename_hint.unwrap_or_else(|| url.split('/').last().unwrap_or("file.bin"));
        return (settings.resolve_save_dir_for(probe_name), true);
    }
    if let Some(dir) = explicit_dir.map(str::trim).filter(|s| !s.is_empty()) {
        return (PathBuf::from(dir), false);
    }
    (state.default_save_dir.clone(), false)
}

#[derive(Deserialize)]
struct EnqueuePayload {
    url: String,
    origin_page_url: Option<String>,
    filename: Option<String>,
    save_dir: Option<String>,
    #[serde(default)]
    custom_folder: Option<bool>,
    connections: Option<usize>,
    headers: Option<HashMap<String, String>>,
    start_immediately: Option<bool>,
    #[serde(default)]
    scheduled_start_epoch: Option<u64>,
    #[serde(default)]
    expected_sha256: Option<String>,
    #[serde(default)]
    tls_profile: Option<String>,
}

async fn enqueue_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<EnqueuePayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(BridgeReply::Error {
                message: "Unauthorized".into(),
            }),
        )
            .into_response();
    }
    let (resolved_dir, use_auto_cat) = resolve_save_dir(
        &state,
        payload.save_dir.as_deref(),
        payload.custom_folder.unwrap_or(false),
        payload.filename.as_deref(),
        &payload.url,
    );
    let settings = load_effective_settings(&state);
    let mut req = BridgeCommand::into_request(
        resolved_dir,
        payload.url,
        payload.origin_page_url,
        payload.filename,
        None,
        payload.connections.or(Some(settings.default_connections)),
        payload.headers,
        payload.start_immediately,
        payload.scheduled_start_epoch,
        payload.expected_sha256,
        payload.tls_profile.or(Some(settings.tls_profile)),
    );
    req.auto_categorize = use_auto_cat;
    match state.engine.enqueue(req).await {
        Ok(task) => (StatusCode::CREATED, Json(BridgeReply::TaskSnapshot { task })).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct ProbePayload {
    url: String,
    filename: Option<String>,
    headers: Option<HashMap<String, String>>,
    tls_profile: Option<String>,
}

#[derive(Serialize)]
struct ProbeResponse {
    final_url: String,
    filename: String,
    total_bytes: Option<u64>,
    accept_ranges: bool,
    etag: Option<String>,
    last_modified: Option<String>,
    content_type: Option<String>,
    content_disposition: Option<String>,
    status_code: u16,
    raw_headers: Vec<(String, String)>,
}

async fn probe_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<ProbePayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let settings = load_effective_settings(&state);
    let profile = payload.tls_profile.unwrap_or(settings.tls_profile);
    match state
        .engine
        .probe(
            &payload.url,
            &payload.headers.unwrap_or_default(),
            payload.filename.as_deref(),
            &profile,
        )
        .await
    {
        Ok(info) => Json(ProbeResponse {
            final_url: info.final_url,
            filename: info.filename,
            total_bytes: info.total_bytes,
            accept_ranges: info.accept_ranges,
            etag: info.etag,
            last_modified: info.last_modified,
            content_type: info.content_type,
            content_disposition: info.content_disposition,
            status_code: info.status_code,
            raw_headers: info.raw_headers,
        })
        .into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct InspectZipPayload {
    url: String,
    headers: Option<HashMap<String, String>>,
    tls_profile: Option<String>,
}

#[derive(Serialize)]
struct InspectZipResponse {
    elapsed_ms: u64,
    entries: Vec<pd_core::RemoteZipEntry>,
}

async fn inspect_zip_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<InspectZipPayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let t0 = Instant::now();
    let settings = load_effective_settings(&state);
    let profile = payload.tls_profile.unwrap_or(settings.tls_profile);
    match state
        .engine
        .inspect_zip(&payload.url, &payload.headers.unwrap_or_default(), &profile)
        .await
    {
        Ok(entries) => Json(InspectZipResponse {
            elapsed_ms: t0.elapsed().as_millis() as u64,
            entries,
        })
        .into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct ExtractZipPayload {
    url: String,
    save_dir: Option<String>,
    entries: Vec<String>,
    headers: Option<HashMap<String, String>>,
    tls_profile: Option<String>,
}

#[derive(Serialize)]
struct ExtractedEntryInfo {
    name: String,
    path: String,
    bytes: u64,
}

#[derive(Serialize)]
struct ExtractZipResponse {
    extracted: Vec<ExtractedEntryInfo>,
}

async fn extract_zip_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<ExtractZipPayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let save_dir = payload
        .save_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.default_save_dir.clone());
    let settings = load_effective_settings(&state);
    let profile = payload.tls_profile.unwrap_or(settings.tls_profile);
    match state
        .engine
        .extract_zip_entries(
            &payload.url,
            &save_dir,
            &payload.entries,
            &payload.headers.unwrap_or_default(),
            &profile,
        )
        .await
    {
        Ok(list) => Json(ExtractZipResponse {
            extracted: list
                .into_iter()
                .map(|(name, p, bytes)| ExtractedEntryInfo {
                    name,
                    path: p.to_string_lossy().into_owned(),
                    bytes,
                })
                .collect(),
        })
        .into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct BandwidthPayload {
    limit_bps: Option<u64>,
}

async fn bandwidth_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<BandwidthPayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    state.engine.set_bandwidth_limit(payload.limit_bps);
    if let Some(ref p) = state.settings_path {
        let mut s = AppSettings::load_or_default(p);
        match payload.limit_bps {
            Some(bps) if bps > 0 => {
                s.global_limit_enabled = true;
                s.global_limit_mbps = bps as f64 / 1_048_576.0;
            }
            _ => s.global_limit_enabled = false,
        }
        let _ = s.save(p);
    }
    Json(BridgeReply::Ok {
        message: "bandwidth updated".into(),
    })
    .into_response()
}

#[derive(Serialize)]
struct ExtensionBridgeSettings {
    default_save_dir: String,
    auto_categorize: bool,
    categories: CategoryFolders,
    recent_folders: Vec<String>,
    dark_theme: bool,
    default_connections: usize,
    captured_extensions: String,
    min_capture_size_mb: u64,
    ignored_domains: String,
    bridge_port: u16,
    global_limit_bps: Option<u64>,
}

async fn settings_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let s = load_effective_settings(&state);
    let recent_folders = state.engine.recent_folders(8).await.unwrap_or_default();
    Json(ExtensionBridgeSettings {
        default_save_dir: s.default_save_dir.clone(),
        auto_categorize: s.auto_categorize,
        categories: s.categories.clone(),
        recent_folders,
        dark_theme: s.dark_theme,
        default_connections: s.default_connections,
        captured_extensions: s.captured_extensions.clone(),
        min_capture_size_mb: s.min_capture_size_mb,
        ignored_domains: s.ignored_domains.clone(),
        bridge_port: state.bridge_port,
        global_limit_bps: state.engine.bandwidth_limit(),
    })
    .into_response()
}

#[derive(Deserialize)]
struct PickFolderPayload {
    initial_dir: Option<String>,
    title: Option<String>,
}

#[derive(Serialize)]
struct PickFolderResponse {
    path: Option<String>,
}

async fn pick_folder_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Json(payload): Json<PickFolderPayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let initial = payload
        .initial_dir
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.default_save_dir.clone());
    let title = payload
        .title
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Select Download Folder".to_string());

    let picked = tokio::task::spawn_blocking(move || {
        pd_core::pick_folder_dialog(Some(&initial), Some(&title))
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .unwrap_or(None);

    Json(PickFolderResponse { path: picked }).into_response()
}

async fn show_main_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if let Some(ref tx) = state.show_main_tx {
        let _ = tx.send(());
    }
    Json(BridgeReply::Ok {
        message: "main window signaled".into(),
    })
    .into_response()
}

#[cfg(windows)]
fn shell_reveal(path_str: &str) {
    use std::os::windows::process::CommandExt;
    let p = FsPath::new(path_str);
    if p.exists() {
        let arg = format!("/select,\"{}\"", p.display());
        let _ = std::process::Command::new("explorer.exe").raw_arg(arg).spawn();
    } else if let Some(parent) = p.parent() {
        let _ = std::process::Command::new("explorer.exe").arg(parent).spawn();
    }
}

#[cfg(not(windows))]
fn shell_reveal(path_str: &str) {
    let p = FsPath::new(path_str);
    let _ = p;
}

#[cfg(windows)]
fn shell_open(path_str: &str) {
    if FsPath::new(path_str).exists() {
        let _ = std::process::Command::new("explorer.exe").arg(path_str).spawn();
    }
}

#[cfg(not(windows))]
fn shell_open(_path_str: &str) {}

async fn reveal_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state.engine.get_snapshot(&id).await {
        Some(snap) => {
            shell_reveal(&snap.final_path);
            Json(BridgeReply::Ok {
                message: "revealed".into(),
            })
            .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn open_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state.engine.get_snapshot(&id).await {
        Some(snap) => {
            shell_open(&snap.final_path);
            Json(BridgeReply::Ok {
                message: "opened".into(),
            })
            .into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn pause_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state.engine.pause(&id).await {
        Ok(()) => Json(BridgeReply::Ok {
            message: "paused".into(),
        })
        .into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

async fn resume_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state.engine.resume(&id).await {
        Ok(()) => Json(BridgeReply::Ok {
            message: "resumed".into(),
        })
        .into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct RefreshPayload {
    new_url: String,
    headers: Option<HashMap<String, String>>,
}

async fn refresh_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(payload): Json<RefreshPayload>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state
        .engine
        .refresh_link(&id, payload.new_url, payload.headers)
        .await
    {
        Ok(()) => Json(BridgeReply::Ok {
            message: "refreshed".into(),
        })
        .into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
struct DeleteQuery {
    #[serde(default)]
    delete_file: Option<bool>,
}

async fn delete_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(query): Query<DeleteQuery>,
) -> impl IntoResponse {
    if !check_auth(&headers, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match state
        .engine
        .remove_with_options(&id, query.delete_file.unwrap_or(false))
        .await
    {
        Ok(()) => Json(BridgeReply::Ok {
            message: "removed".into(),
        })
        .into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(BridgeReply::Error {
                message: e.to_string(),
            }),
        )
            .into_response(),
    }
}

async fn ws_handler(
    State(state): State<BridgeState>,
    headers: HeaderMap,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    if !is_allowed_origin(origin) {
        return StatusCode::FORBIDDEN.into_response();
    }

    let token_ok = query
        .token
        .as_deref()
        .map(|t| constant_time_eq(t, &state.token))
        .unwrap_or(false)
        || check_auth(&headers, &state.token);

    if !token_ok {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    ws.on_upgrade(move |socket| handle_ws_socket(socket, state))
}

async fn handle_ws_socket(socket: WebSocket, state: BridgeState) {
    let (mut sender, mut receiver) = socket.split();
    let mut events_rx = state.engine.subscribe();

    loop {
        tokio::select! {
            Ok(snap) = events_rx.recv() => {
                if let Ok(json) = serde_json::to_string(&BridgeReply::TaskSnapshot { task: snap }) {
                    if sender.send(Message::Text(json.into())).await.is_err() {
                        break;
                    }
                }
            }
            Some(msg_res) = receiver.next() => {
                let Ok(msg) = msg_res else { break };
                let Message::Text(text) = msg else { continue };
                let reply = match serde_json::from_str::<BridgeCommand>(&text) {
                    Ok(cmd) => dispatch_command(&state, cmd).await,
                    Err(e) => BridgeReply::Error { message: e.to_string() },
                };
                if let Ok(json) = serde_json::to_string(&reply) {
                    if sender.send(Message::Text(json.into())).await.is_err() {
                        break;
                    }
                }
            }
            else => break,
        }
    }
}

pub async fn dispatch_command(state: &BridgeState, cmd: BridgeCommand) -> BridgeReply {
    match cmd {
        BridgeCommand::Ping => BridgeReply::Pong {
            app: "pd-manager".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        BridgeCommand::GetBridgeConfig => BridgeReply::BridgeConfig {
            port: state.bridge_port,
            token: state.token.clone(),
            auto_started: false,
        },
        BridgeCommand::ListTasks => BridgeReply::TaskList {
            tasks: state.engine.list_snapshots().await,
        },
        BridgeCommand::EnqueueDownload {
            url,
            origin_page_url,
            filename,
            save_dir,
            connections,
            headers,
            start_immediately,
            scheduled_start_epoch,
            expected_sha256,
            tls_profile,
        } => {
            let has_explicit = save_dir.as_deref().map(str::trim).is_some_and(|s| !s.is_empty());
            let (resolved_dir, use_auto_cat) = resolve_save_dir(
                state,
                save_dir.as_deref(),
                has_explicit,
                filename.as_deref(),
                &url,
            );
            let mut req = BridgeCommand::into_request(
                resolved_dir,
                url,
                origin_page_url,
                filename,
                None,
                connections,
                headers,
                start_immediately,
                scheduled_start_epoch,
                expected_sha256,
                tls_profile,
            );
            req.auto_categorize = use_auto_cat;
            match state.engine.enqueue(req).await {
                Ok(task) => BridgeReply::TaskSnapshot { task },
                Err(e) => BridgeReply::Error {
                    message: e.to_string(),
                },
            }
        }
        BridgeCommand::Pause { id } => match state.engine.pause(&id).await {
            Ok(()) => BridgeReply::Ok {
                message: "paused".into(),
            },
            Err(e) => BridgeReply::Error {
                message: e.to_string(),
            },
        },
        BridgeCommand::Resume { id } => match state.engine.resume(&id).await {
            Ok(()) => BridgeReply::Ok {
                message: "resumed".into(),
            },
            Err(e) => BridgeReply::Error {
                message: e.to_string(),
            },
        },
        BridgeCommand::RefreshLink {
            id,
            new_url,
            headers,
        } => match state.engine.refresh_link(&id, new_url, headers).await {
            Ok(()) => BridgeReply::Ok {
                message: "refreshed".into(),
            },
            Err(e) => BridgeReply::Error {
                message: e.to_string(),
            },
        },
        BridgeCommand::Remove { id, delete_file } => {
            match state
                .engine
                .remove_with_options(&id, delete_file.unwrap_or(false))
                .await
            {
                Ok(()) => BridgeReply::Ok {
                    message: "removed".into(),
                },
                Err(e) => BridgeReply::Error {
                    message: e.to_string(),
                },
            }
        }
        BridgeCommand::SetBandwidthLimit { limit_bps } => {
            state.engine.set_bandwidth_limit(limit_bps);
            BridgeReply::Ok {
                message: "bandwidth limit updated".into(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pd_core::EngineConfig;
    use tempfile::tempdir;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    #[tokio::test]
    async fn ws_bridge_rejects_unauthenticated_and_accepts_extension_origin() {
        let dir = tempdir().unwrap();
        let engine = DownloadEngine::open(EngineConfig {
            db_path: dir.path().join("bridge.sqlite"),
            ..Default::default()
        })
        .unwrap();

        let state = BridgeState::new(
            engine,
            "pd_test_secret_token_1234567890".into(),
            dir.path().to_path_buf(),
        );
        let (addr, handle) = start_bridge_server(state, 0).await.unwrap();

        // 1. Rejects missing token
        let bad = tokio_tungstenite::connect_async(format!("ws://{addr}/ws")).await;
        assert!(bad.is_err());

        // 2. Rejects evil web Origin even with valid token
        let mut evil_req = format!("ws://{addr}/ws?token=pd_test_secret_token_1234567890")
            .into_client_request()
            .unwrap();
        evil_req
            .headers_mut()
            .insert("Origin", "https://evil.example.com".parse().unwrap());
        assert!(tokio_tungstenite::connect_async(evil_req).await.is_err());

        // 3. Accepts valid extension Origin + Bearer token and replies to Ping
        let mut good_req = format!("ws://{addr}/ws?token=pd_test_secret_token_1234567890")
            .into_client_request()
            .unwrap();
        good_req
            .headers_mut()
            .insert("Origin", "chrome-extension://pdmanagerext".parse().unwrap());
        let (mut ws, _) = tokio_tungstenite::connect_async(good_req).await.unwrap();
        ws.send(tokio_tungstenite::tungstenite::Message::Text(
            r#"{"type":"ping"}"#.into(),
        ))
        .await
        .unwrap();
        let msg = ws.next().await.unwrap().unwrap().into_text().unwrap();
        assert!(msg.contains("pd-manager"));

        // 4. Bridge Remove with delete_file=Some(true) deletes underlying disk file cleanly
        let sample_file = dir.path().join("to_delete.bin");
        std::fs::write(&sample_file, b"hello").unwrap();
        let req = pd_core::DownloadRequest {
            url: "http://127.0.0.1:9/unused.bin".into(),
            save_dir: dir.path().to_path_buf(),
            filename: Some("to_delete.bin".into()),
            start_immediately: false,
            ..Default::default()
        };
        let queued = state_clone_test(&dir, req, &sample_file).await;
        assert!(queued);

        handle.abort();
    }

    async fn state_clone_test(
        dir: &tempfile::TempDir,
        req: pd_core::DownloadRequest,
        sample_file: &std::path::Path,
    ) -> bool {
        let engine = DownloadEngine::open(EngineConfig {
            db_path: dir.path().join("bridge-del.sqlite"),
            ..Default::default()
        })
        .unwrap();
        let state = BridgeState::new(engine, "tok".into(), dir.path().to_path_buf());
        let reply = dispatch_command(
            &state,
            BridgeCommand::EnqueueDownload {
                url: req.url,
                origin_page_url: None,
                filename: req.filename,
                save_dir: Some(req.save_dir.to_string_lossy().into_owned()),
                connections: Some(1),
                headers: None,
                start_immediately: Some(false),
                scheduled_start_epoch: None,
                expected_sha256: None,
                tls_profile: None,
            },
        )
        .await;
        let BridgeReply::TaskSnapshot { task } = reply else {
            return false;
        };
        assert!(sample_file.exists());
        let rm = dispatch_command(
            &state,
            BridgeCommand::Remove {
                id: task.id,
                delete_file: Some(true),
            },
        )
        .await;
        matches!(rm, BridgeReply::Ok { .. }) && !sample_file.exists()
    }
}
