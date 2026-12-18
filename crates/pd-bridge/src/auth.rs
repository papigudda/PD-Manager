use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Generates or loads a per-install bearer secret for authenticating local IPC requests.
pub fn load_or_create_token(token_path: &Path) -> std::io::Result<String> {
    if token_path.exists() {
        let existing = fs::read_to_string(token_path)?.trim().to_string();
        if existing.len() >= 24 {
            return Ok(existing);
        }
    }
    if let Some(parent) = token_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    let pid = std::process::id() as u128;
    let mixed = seed ^ (pid << 64) ^ 0x9e37_79b9_7f4a_7c15_f39c_cafe_babe_1234;
    let token = format!("pd_{mixed:032x}");
    fs::write(token_path, &token)?;
    Ok(token)
}

/// Constant-time string comparison to avoid timing leaks on local Bearer tokens.
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Rejects `http://` / `https://` browser origins so arbitrary websites cannot open
/// WebSockets to `127.0.0.1` and hijack downloads.
pub fn is_allowed_origin(origin: Option<&str>) -> bool {
    match origin {
        None => true, // Native desktop CLI / non-browser client using Bearer token
        Some(orig) => {
            let lower = orig.trim().to_ascii_lowercase();
            lower.starts_with("chrome-extension://")
                || lower.starts_with("moz-extension://")
                || lower.starts_with("extension://")
                || lower.starts_with("safari-web-extension://")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn enforces_extension_only_browser_origins_and_constant_time_tokens() {
        assert!(is_allowed_origin(Some("chrome-extension://abcdefghijklmnop")));
        assert!(is_allowed_origin(Some("moz-extension://1234-5678")));
        assert!(is_allowed_origin(None));

        assert!(!is_allowed_origin(Some("https://evil.example.com")));
        assert!(!is_allowed_origin(Some("http://localhost:3000")));

        assert!(constant_time_eq("pd_abc123", "pd_abc123"));
        assert!(!constant_time_eq("pd_abc123", "pd_abc124"));
    }

    #[test]
    fn persists_and_reloads_install_token() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("bridge-token.txt");
        let t1 = load_or_create_token(&path).unwrap();
        let t2 = load_or_create_token(&path).unwrap();
        assert_eq!(t1, t2);
        assert!(t1.starts_with("pd_"));
    }
}
