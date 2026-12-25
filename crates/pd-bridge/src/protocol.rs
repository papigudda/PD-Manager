use std::collections::HashMap;
use std::path::PathBuf;

use pd_core::{DownloadRequest, DownloadSnapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeCommand {
    Ping,
    GetBridgeConfig,
    ListTasks,
    EnqueueDownload {
        url: String,
        origin_page_url: Option<String>,
        filename: Option<String>,
        save_dir: Option<String>,
        connections: Option<usize>,
        headers: Option<HashMap<String, String>>,
        start_immediately: Option<bool>,
        #[serde(default)]
        scheduled_start_epoch: Option<u64>,
        #[serde(default)]
        expected_sha256: Option<String>,
        #[serde(default)]
        tls_profile: Option<String>,
    },
    Pause {
        id: String,
    },
    Resume {
        id: String,
    },
    RefreshLink {
        id: String,
        new_url: String,
        headers: Option<HashMap<String, String>>,
    },
    Remove {
        id: String,
        #[serde(default)]
        delete_file: Option<bool>,
    },
    SetBandwidthLimit {
        limit_bps: Option<u64>,
    },
}

impl BridgeCommand {
    pub fn into_request(
        default_save_dir: PathBuf,
        url: String,
        origin_page_url: Option<String>,
        filename: Option<String>,
        save_dir: Option<String>,
        connections: Option<usize>,
        headers: Option<HashMap<String, String>>,
        start_immediately: Option<bool>,
        scheduled_start_epoch: Option<u64>,
        expected_sha256: Option<String>,
        tls_profile: Option<String>,
    ) -> DownloadRequest {
        DownloadRequest {
            url,
            origin_page_url,
            save_dir: save_dir.map(PathBuf::from).unwrap_or(default_save_dir),
            filename: filename
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(|s| pd_core::guard::sanitize_filename(&s)),
            connections: connections.unwrap_or(16).clamp(1, 32),
            aimd: true,
            expected_sha256: expected_sha256.filter(|s| !s.trim().is_empty()),
            tls_profile: tls_profile.unwrap_or_else(|| "chrome".into()),
            headers: headers.unwrap_or_default(),
            start_immediately: start_immediately.unwrap_or(true),
            scheduled_start_epoch,
            auto_categorize: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeReply {
    Pong {
        app: String,
        version: String,
    },
    BridgeConfig {
        port: u16,
        token: String,
        auto_started: bool,
    },
    TaskList {
        tasks: Vec<DownloadSnapshot>,
    },
    TaskSnapshot {
        task: DownloadSnapshot,
    },
    Ok {
        message: String,
    },
    Error {
        message: String,
    },
}
