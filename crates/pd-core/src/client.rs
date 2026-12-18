use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use futures_util::StreamExt;
use http::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG,
    LAST_MODIFIED, RANGE,
};
use http::{HeaderMap, HeaderName, HeaderValue};
use wreq::{Client, Proxy};
use wreq_util::{Emulation, Platform, Profile};

use crate::error::{CoreError, Result};
use crate::guard::{
    detect_html_block_page, extract_content_disposition_filename, extract_filename,
    sanitize_filename,
};
use crate::remote_zip::{
    entry_fetch_bounds, extract_local_entry_payload, parse_central_directory, parse_eocd,
    RemoteZipEntry,
};
use crate::settings::ProxyMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowserProfile {
    Chrome,
    Edge,
    Firefox,
    Safari,
}

impl BrowserProfile {
    pub fn from_label(label: &str) -> Self {
        let lower = label.to_ascii_lowercase();
        if lower.contains("firefox") {
            Self::Firefox
        } else if lower.contains("edge") {
            Self::Edge
        } else if lower.contains("safari") {
            Self::Safari
        } else {
            Self::Chrome
        }
    }

    pub fn into_emulation(self) -> Emulation {
        let (profile, platform) = match self {
            Self::Chrome => (Profile::Chrome147, Platform::Windows),
            Self::Edge => (Profile::Edge147, Platform::Windows),
            Self::Firefox => (Profile::Firefox149, Platform::Windows),
            Self::Safari => (Profile::Safari26_4, Platform::MacOS),
        };
        Emulation::builder()
            .profile(profile)
            .platform(platform)
            .build()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ClientConfig {
    pub profile: BrowserProfile,
    pub connect_timeout_secs: u64,
    pub read_timeout_secs: u64,
    pub proxy_mode: ProxyMode,
    pub proxy_url: String,
    pub proxy_username: String,
    pub proxy_password: String,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            profile: BrowserProfile::Chrome,
            connect_timeout_secs: 15,
            read_timeout_secs: 25,
            proxy_mode: ProxyMode::Direct,
            proxy_url: String::new(),
            proxy_username: String::new(),
            proxy_password: String::new(),
        }
    }
}

pub fn build_http_client(profile: BrowserProfile) -> Result<Client> {
    build_http_client_with_config(&ClientConfig {
        profile,
        ..Default::default()
    })
}

pub fn build_http_client_with_config(cfg: &ClientConfig) -> Result<Client> {
    let mut builder = Client::builder()
        .emulation(cfg.profile.into_emulation())
        .connect_timeout(Duration::from_secs(cfg.connect_timeout_secs.max(3)))
        .read_timeout(Duration::from_secs(cfg.read_timeout_secs.max(5)))
        .tcp_nodelay(true)
        .tcp_keepalive(Some(Duration::from_secs(30)))
        .tcp_keepalive_interval(Some(Duration::from_secs(10)))
        .tcp_recv_buffer_size(Some(512 * 1024))
        .pool_max_idle_per_host(32)
        .pool_idle_timeout(Some(Duration::from_secs(90)));

    match cfg.proxy_mode {
        ProxyMode::Direct => {
            builder = builder.no_proxy();
        }
        ProxyMode::System => {}
        ProxyMode::Manual => {
            let trimmed = cfg.proxy_url.trim();
            if !trimmed.is_empty() {
                let uri = if trimmed.contains("://") {
                    trimmed.to_string()
                } else {
                    format!("http://{trimmed}")
                };
                let mut proxy = Proxy::all(&uri)
                    .map_err(|e| CoreError::Transport(format!("invalid proxy URL '{uri}': {e}")))?;
                if !cfg.proxy_username.trim().is_empty() {
                    proxy = proxy.basic_auth(cfg.proxy_username.trim(), &cfg.proxy_password);
                }
                builder = builder.proxy(proxy);
            }
        }
    }

    builder
        .build()
        .map_err(|e| CoreError::Transport(e.to_string()))
}

pub fn to_header_map(headers: &HashMap<String, String>) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (k, v) in headers {
        // Keep BoringSSL Chrome/Edge/Firefox impersonation User-Agent coherent with TLS & sec-ch-ua.
        if k.eq_ignore_ascii_case("user-agent") {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            map.insert(name, val);
        }
    }
    map
}

#[derive(Debug, Clone)]
pub struct PreflightInfo {
    pub final_url: String,
    pub filename: String,
    pub total_bytes: Option<u64>,
    pub accept_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub content_type: Option<String>,
    pub content_disposition: Option<String>,
    pub status_code: u16,
    pub raw_headers: Vec<(String, String)>,
    pub stripped_referer: bool,
}

fn collect_headers(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .filter_map(|(k, v)| {
            v.to_str()
                .ok()
                .map(|val| (k.as_str().to_string(), val.to_string()))
        })
        .collect()
}

fn header_str(headers: &HeaderMap, name: http::HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn parse_content_range_total(header_val: Option<&str>) -> Option<u64> {
    let val = header_val?;
    let total_part = val.split('/').nth(1)?.trim();
    if total_part == "*" {
        return None;
    }
    total_part.parse::<u64>().ok()
}

fn resolve_effective_filename(
    suggested_filename: Option<&str>,
    content_disposition: Option<&str>,
    final_url: &str,
) -> String {
    if let Some(raw) = suggested_filename.map(str::trim).filter(|s| !s.is_empty()) {
        // If an auto-captured name looks like a huge raw JWT/opaque URL segment (> 100 chars)
        // and the server gave an explicit Content-Disposition filename, prefer Content-Disposition.
        if raw.chars().count() > 100 {
            if let Some(cd_name) = extract_content_disposition_filename(content_disposition) {
                return cd_name;
            }
        }
        return sanitize_filename(raw);
    }
    extract_filename(content_disposition, final_url)
}

/// Probes remote URL via `HEAD`, falling back to `GET Range: bytes=0-0` if `HEAD` is rejected
/// (including `401`/`403`/`405` on GET-only signed URLs) or omits `Content-Length`.
pub async fn probe_url(
    client: &Client,
    url: &str,
    extra_headers: &HashMap<String, String>,
    suggested_filename: Option<&str>,
) -> Result<PreflightInfo> {
    let hmap = to_header_map(extra_headers);

    if let Ok(head_resp) = client.head(url).headers(hmap.clone()).send().await {
        let status = head_resp.status().as_u16();
        if head_resp.status().is_success() {
            let final_url = head_resp.uri().to_string();
            let cd = header_str(head_resp.headers(), CONTENT_DISPOSITION);
            let ct = header_str(head_resp.headers(), CONTENT_TYPE);
            let etag = header_str(head_resp.headers(), ETAG);
            let last_modified = header_str(head_resp.headers(), LAST_MODIFIED);
            let accept_ranges = header_str(head_resp.headers(), ACCEPT_RANGES)
                .map(|v| v.eq_ignore_ascii_case("bytes"))
                .unwrap_or(false);
            let total_bytes = header_str(head_resp.headers(), CONTENT_LENGTH)
                .and_then(|v| v.parse::<u64>().ok())
                .or_else(|| head_resp.content_length());
            let filename = resolve_effective_filename(suggested_filename, cd.as_deref(), &final_url);

            if let Some(reason) =
                detect_html_block_page(ct.as_deref(), cd.as_deref(), &[], &filename)
            {
                return Err(CoreError::HtmlBlockPage { reason });
            }

            let raw_headers = collect_headers(head_resp.headers());
            if total_bytes.is_some() {
                return Ok(PreflightInfo {
                    final_url,
                    filename,
                    total_bytes,
                    accept_ranges,
                    etag,
                    last_modified,
                    content_type: ct,
                    content_disposition: cd,
                    status_code: status,
                    raw_headers,
                    stripped_referer: false,
                });
            }
        }
    }

    // Fallback: GET with Range: bytes=0-0 (handles GET-only S3/R2/Cloudflare/HubCloud signed links)
    let mut stripped_referer = false;
    let mut get_resp = client
        .get(url)
        .headers(hmap.clone())
        .header(RANGE, "bytes=0-0")
        .send()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;

    let mut status = get_resp.status().as_u16();
    // Some signed CDNs block hotlink Referer headers on direct CDN tokens; retry cleanly without Referer.
    if (status == 401 || status == 403)
        && extra_headers
            .keys()
            .any(|k| k.eq_ignore_ascii_case("referer") || k.eq_ignore_ascii_case("origin"))
    {
        let mut clean = extra_headers.clone();
        clean.retain(|k, _| !k.eq_ignore_ascii_case("referer") && !k.eq_ignore_ascii_case("origin"));
        if let Ok(retry_resp) = client
            .get(url)
            .headers(to_header_map(&clean))
            .header(RANGE, "bytes=0-0")
            .send()
            .await
        {
            if retry_resp.status().is_success() {
                stripped_referer = true;
            }
            status = retry_resp.status().as_u16();
            get_resp = retry_resp;
        }
    }

    if status == 401 || status == 403 {
        return Err(CoreError::UrlExpired { status });
    }
    if status == 429 || status == 503 {
        let retry_after = header_str(get_resp.headers(), http::header::RETRY_AFTER)
            .and_then(|v| v.parse::<u64>().ok());
        return Err(CoreError::RateLimited {
            status,
            retry_after_secs: retry_after,
        });
    }
    if !get_resp.status().is_success() {
        return Err(CoreError::Transport(format!("HTTP {status} from {url}")));
    }

    let final_url = get_resp.uri().to_string();
    let cd = header_str(get_resp.headers(), CONTENT_DISPOSITION);
    let ct = header_str(get_resp.headers(), CONTENT_TYPE);
    let etag = header_str(get_resp.headers(), ETAG);
    let last_modified = header_str(get_resp.headers(), LAST_MODIFIED);
    let content_range = header_str(get_resp.headers(), CONTENT_RANGE);
    let accept_ranges = status == 206
        || header_str(get_resp.headers(), ACCEPT_RANGES)
            .map(|v| v.eq_ignore_ascii_case("bytes"))
            .unwrap_or(false);
    let total_bytes = parse_content_range_total(content_range.as_deref()).or_else(|| {
        header_str(get_resp.headers(), CONTENT_LENGTH).and_then(|v| v.parse::<u64>().ok())
    });
    let filename = resolve_effective_filename(suggested_filename, cd.as_deref(), &final_url);

    let raw_headers = collect_headers(get_resp.headers());
    // Read only first 1 KiB safely so non-range 200 OK huge files never buffer into RAM during probe.
    let mut sample = Vec::with_capacity(1024);
    let mut stream = get_resp.bytes_stream();
    while sample.len() < 1024 {
        match stream.next().await {
            Some(Ok(chunk)) => {
                let take = (1024 - sample.len()).min(chunk.len());
                sample.extend_from_slice(&chunk[..take]);
            }
            Some(Err(e)) => {
                if sample.is_empty() {
                    return Err(CoreError::Transport(e.to_string()));
                }
                break;
            }
            None => break,
        }
    }

    if let Some(reason) = detect_html_block_page(ct.as_deref(), cd.as_deref(), &sample, &filename) {
        return Err(CoreError::HtmlBlockPage { reason });
    }

    Ok(PreflightInfo {
        final_url,
        filename,
        total_bytes,
        accept_ranges,
        etag,
        last_modified,
        content_type: ct,
        content_disposition: cd,
        status_code: status,
        raw_headers,
        stripped_referer,
    })
}

/// Fetches only the EOCD + Central Directory of a remote `.zip` over HTTP Range requests.
pub async fn inspect_remote_zip(
    client: &Client,
    url: &str,
    extra_headers: &HashMap<String, String>,
) -> Result<Vec<RemoteZipEntry>> {
    let info = probe_url(client, url, extra_headers, Some("archive.zip")).await?;
    let total = info
        .total_bytes
        .ok_or_else(|| CoreError::RemoteZipInvalid("server omitted Content-Length".into()))?;
    if !info.accept_ranges {
        return Err(CoreError::RemoteZipInvalid(
            "server does not support HTTP Range requests".into(),
        ));
    }

    let hmap = to_header_map(extra_headers);
    let tail_len = total.min(65_557);
    let tail_start = total - tail_len;
    let tail_resp = client
        .get(&info.final_url)
        .headers(hmap.clone())
        .header(RANGE, format!("bytes={tail_start}-{}", total - 1))
        .send()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;
    if tail_resp.status().as_u16() != 206 {
        return Err(CoreError::RemoteZipInvalid(format!(
            "expected HTTP 206 for EOCD tail, got {}",
            tail_resp.status()
        )));
    }
    let tail_bytes = tail_resp
        .bytes()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;
    let eocd = parse_eocd(&tail_bytes)?;

    if eocd.central_dir_size == 0 {
        return Ok(Vec::new());
    }
    let cd_end = eocd.central_dir_offset + eocd.central_dir_size - 1;
    let cd_resp = client
        .get(&info.final_url)
        .headers(hmap)
        .header(RANGE, format!("bytes={}-{cd_end}", eocd.central_dir_offset))
        .send()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;
    let cd_bytes = cd_resp
        .bytes()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;

    parse_central_directory(&cd_bytes)
}

/// Downloads a single entry from a remote ZIP archive using HTTP `Range` without downloading the rest.
pub async fn extract_remote_zip_entry(
    client: &Client,
    url: &str,
    entry: &RemoteZipEntry,
    output_path: &Path,
    extra_headers: &HashMap<String, String>,
) -> Result<u64> {
    let (start, end) = entry_fetch_bounds(entry);
    let resp = client
        .get(url)
        .headers(to_header_map(extra_headers))
        .header(RANGE, format!("bytes={start}-{end}"))
        .send()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;
    if !resp.status().is_success() {
        return Err(CoreError::Transport(format!(
            "failed fetching ZIP entry '{}': HTTP {}",
            entry.name,
            resp.status()
        )));
    }
    let slice = resp
        .bytes()
        .await
        .map_err(|e| CoreError::Transport(e.to_string()))?;
    let payload = extract_local_entry_payload(&slice, entry)?;
    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(output_path, &payload)?;
    Ok(payload.len() as u64)
}
