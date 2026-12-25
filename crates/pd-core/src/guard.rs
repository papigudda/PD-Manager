/// Binary file extensions where receiving an HTML page indicates a WAF/CAPTCHA block.
const BINARY_EXTENSIONS: &[&str] = &[
    ".iso", ".img", ".zip", ".7z", ".tar", ".gz", ".xz", ".zst", ".bz2", ".rar",
    ".exe", ".msi", ".dmg", ".pkg", ".deb", ".rpm", ".apk", ".appimage",
    ".mp4", ".mkv", ".webm", ".avi", ".mov", ".mp3", ".flac", ".wav",
    ".bin", ".whl", ".pt", ".safetensors", ".onnx", ".torrent",
];

pub fn looks_like_binary_filename(filename: &str) -> bool {
    let lower = filename.to_ascii_lowercase();
    BINARY_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

/// Checks whether a response appears to be an HTML WAF/CAPTCHA/login interstitial instead of
/// the requested binary payload.
pub fn detect_html_block_page(
    content_type: Option<&str>,
    content_disposition: Option<&str>,
    first_bytes: &[u8],
    target_filename: &str,
) -> Option<String> {
    let expects_binary = looks_like_binary_filename(target_filename);
    let ct_lower = content_type.unwrap_or("").to_ascii_lowercase();
    let cd_lower = content_disposition.unwrap_or("").to_ascii_lowercase();

    // Explicit attachment of an actual .html file is legitimate.
    if target_filename.to_ascii_lowercase().ends_with(".html")
        || target_filename.to_ascii_lowercase().ends_with(".htm")
    {
        return None;
    }

    if expects_binary
        && (ct_lower.contains("text/html") || ct_lower.contains("application/xhtml+xml"))
        && !cd_lower.contains("attachment")
    {
        return Some(format!(
            "Server returned Content-Type '{ct_lower}' for binary file '{target_filename}'"
        ));
    }

    if expects_binary && !first_bytes.is_empty() {
        let head = String::from_utf8_lossy(&first_bytes[..first_bytes.len().min(1024)]);
        let trimmed = head.trim_start().to_ascii_lowercase();
        let starts_html = trimmed.starts_with("<!doctype html")
            || trimmed.starts_with("<html")
            || trimmed.starts_with("<head");
        if starts_html {
            return Some(format!(
                "Response payload starts with HTML markup instead of binary data for '{target_filename}'"
            ));
        }
    }

    None
}

const MAX_FILENAME_CHARS: usize = 110;

fn fnv1a_hash8(s: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.as_bytes() {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

fn is_windows_reserved_stem(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Splits `(stem, dot_ext)` only when `ext` looks like a genuine file extension (`1..=10` ASCII alnum),
/// ignoring huge JWT/base64 segments like `ag1.eyJhcy...`.
pub fn split_safe_extension(name: &str) -> (&str, &str) {
    if let Some(dot_idx) = name.rfind('.') {
        if dot_idx > 0 {
            let ext = &name[dot_idx + 1..];
            if (1..=10).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
                // Preserve common double archive extensions like .tar.gz / .tar.zst
                let stem_before = &name[..dot_idx];
                if let Some(prev_dot) = stem_before.rfind('.') {
                    let mid = &stem_before[prev_dot + 1..];
                    if prev_dot > 0 && mid.eq_ignore_ascii_case("tar") {
                        return (&name[..prev_dot], &name[prev_dot..]);
                    }
                }
                return (&name[..dot_idx], &name[dot_idx..]);
            }
        }
    }
    (name, "")
}

/// Sanitizes a filename to remove path traversal characters, invalid Windows chars,
/// Windows reserved device names, and enforces a safe `<= 110` char ceiling so `.pdpart` and `(N)` stay valid.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("download.bin")
        .trim()
        .trim_matches('"');

    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    // Windows forbids trailing dots or spaces in filenames.
    let trimmed = cleaned.trim_end_matches(|c| c == '.' || c == ' ').trim();
    if trimmed.is_empty() {
        return "download.bin".to_string();
    }

    let (stem, ext) = split_safe_extension(trimmed);
    let safe_stem = stem.trim_end_matches(|c| c == '.' || c == ' ');
    let safe_stem = if safe_stem.is_empty() {
        "download"
    } else {
        safe_stem
    };

    let mut normalized = if is_windows_reserved_stem(safe_stem) {
        format!("_{safe_stem}{ext}")
    } else {
        format!("{safe_stem}{ext}")
    };

    if normalized.chars().count() > MAX_FILENAME_CHARS {
        let hash = fnv1a_hash8(trimmed);
        let (n_stem, n_ext) = split_safe_extension(&normalized);
        let reserve = 1 + hash.len() + n_ext.chars().count();
        let keep_chars = MAX_FILENAME_CHARS.saturating_sub(reserve).max(16);
        let prefix: String = n_stem
            .chars()
            .take(keep_chars)
            .collect::<String>()
            .trim_end_matches(|c| c == '.' || c == ' ' || c == '_')
            .to_string();
        let prefix = if prefix.is_empty() {
            "download".to_string()
        } else {
            prefix
        };
        normalized = format!("{prefix}_{hash}{n_ext}");
    }

    normalized
}

/// Extracts and sanitizes a filename strictly from a `Content-Disposition` header if present.
pub fn extract_content_disposition_filename(content_disposition: Option<&str>) -> Option<String> {
    let cd = content_disposition?;
    for part in cd.split(';') {
        let trimmed = part.trim();
        let lower_prefix = trimmed.get(..10).map(|s| s.to_ascii_lowercase());
        if lower_prefix.as_deref() == Some("filename*=") {
            let val = &trimmed[10..];
            let raw = val.split("''").nth(1).unwrap_or(val).trim_matches('"');
            let decoded = percent_decode(raw);
            if !decoded.trim().is_empty() {
                return Some(sanitize_filename(&decoded));
            }
        }
        let lower_short = trimmed.get(..9).map(|s| s.to_ascii_lowercase());
        if lower_short.as_deref() == Some("filename=") {
            let raw = trimmed[9..].trim_matches('"');
            let decoded = percent_decode(raw);
            if !decoded.trim().is_empty() {
                return Some(sanitize_filename(&decoded));
            }
        }
    }
    None
}

/// Resolves a filename from `Content-Disposition` first, then from the final URL path.
pub fn extract_filename(content_disposition: Option<&str>, url: &str) -> String {
    if let Some(cd_name) = extract_content_disposition_filename(content_disposition) {
        return cd_name;
    }

    let without_query = url.split(['?', '#']).next().unwrap_or(url);
    if let Some(last) = without_query.rsplit('/').next() {
        let decoded = percent_decode(last);
        if !decoded.is_empty() && decoded.contains('.') {
            return sanitize_filename(&decoded);
        }
    }
    "download.bin".to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_html_waf_pages_on_binary_targets() {
        let waf = b"<!DOCTYPE html><html><title>Just a moment...</title></html>";
        assert!(detect_html_block_page(
            Some("text/html; charset=utf-8"),
            None,
            waf,
            "dataset.tar.zst"
        )
        .is_some());

        // Magic-byte guard catches even if server lies with application/octet-stream.
        assert!(detect_html_block_page(
            Some("application/octet-stream"),
            None,
            waf,
            "ubuntu.iso"
        )
        .is_some());
        assert!(detect_html_block_page(
            Some("application/x-bittorrent"),
            None,
            waf,
            "ubuntu.torrent"
        )
        .is_some());

        // Real ZIP magic bytes pass.
        assert!(detect_html_block_page(
            Some("application/zip"),
            None,
            b"PK\x03\x04\x14\x00",
            "archive.zip"
        )
        .is_none());
    }

    #[test]
    fn extracts_and_sanitizes_filenames() {
        assert_eq!(
            extract_filename(
                Some("attachment; filename*=UTF-8''ubuntu%2026.04.iso"),
                "https://example.org/dl?id=1"
            ),
            "ubuntu 26.04.iso"
        );
        assert_eq!(
            extract_filename(None, "https://cdn.example.org/files/setup-v1.exe?token=abc"),
            "setup-v1.exe"
        );
        assert_eq!(sanitize_filename("../../evil:name?.exe"), "evil_name_.exe");
        assert_eq!(sanitize_filename("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_filename("report.pdf . . "), "report.pdf");

        // Overlong JWT URL token must cap cleanly under 110 chars and open on NTFS/disk
        let jwt = format!("ag1.{}.{}", "eyJhcyI6NTg5NjUsImMiOiJBMQ".repeat(8), "sig".repeat(12));
        let url = format!("https://tunnel5.dlproxy.uk/download/{jwt}");
        let resolved = extract_filename(None, &url);
        assert!(resolved.chars().count() <= 110, "too long: {}", resolved.len());
        assert!(resolved.starts_with("ag1.eyJ"));

        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join(format!("{resolved}.pdpart"));
        std::fs::File::create(&file_path).unwrap();
        assert!(file_path.exists());
    }
}
