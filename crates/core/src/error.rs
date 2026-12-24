use serde::{Deserialize, Serialize};

/// Kode stabil untuk GUI, CLI, dan otomasi. Jangan mengganti nama yang sudah dirilis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    UnsupportedFormat,
    UnsupportedStructure,
    FormatMismatch,
    InvalidOptions,
    PermissionDenied,
    NotFound,
    OutputExists,
    InsufficientDisk,
    LimitExceeded,
    CorruptInput,
    OutputInvalid,
    /// Butuh FFmpeg yang belum diaktifkan atau tidak punya encoder-nya.
    EngineMissing,
    Cancelled,
    InternalError,
}

#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[error("{message}")]
pub struct ConvertError {
    pub code: ErrorCode,
    pub message: String,
}

impl ConvertError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl From<std::io::Error> for ConvertError {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind as K;
        let code = match e.kind() {
            K::NotFound => ErrorCode::NotFound,
            K::PermissionDenied | K::ReadOnlyFilesystem => ErrorCode::PermissionDenied,
            K::AlreadyExists => ErrorCode::OutputExists,
            K::StorageFull | K::QuotaExceeded => ErrorCode::InsufficientDisk,
            _ => ErrorCode::InternalError,
        };
        Self::new(code, e.to_string())
    }
}
