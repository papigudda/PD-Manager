use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Storage error: {0}")]
    Storage(#[from] pd_storage::StorageError),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("HTTP/TLS transport error: {0}")]
    Transport(String),

    #[error("HTML Block-Page Guard aborted binary download: {reason}")]
    HtmlBlockPage { reason: String },

    #[error("Signed URL expired or access denied (HTTP {status})")]
    UrlExpired { status: u16 },

    #[error("Rate limited by remote host (HTTP {status})")]
    RateLimited { status: u16, retry_after_secs: Option<u64> },

    #[error("Invalid remote ZIP structure: {0}")]
    RemoteZipInvalid(String),

    #[error("Download task '{0}' not found")]
    TaskNotFound(String),

    #[error("Download cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, CoreError>;
