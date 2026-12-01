use serde::Serialize;
use std::io;
use std::path::Path;

/// Machine-readable error codes. Serialised as `snake_case` strings so the frontend can map
/// them to user-facing messages. Keep in sync with `AppErrorCode` in
/// `src/app/core/error/app-error.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppErrorCode {
    NotFound,
    PermissionDenied,
    /// Any other I/O error.
    Io,
    /// A worker ended unexpectedly (a bug on our side).
    Internal,
}

/// The one error shape that crosses to the frontend: `{ code, message, path }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: AppErrorCode,
    /// Technical text in English – the UI shows its own translated text for `code`.
    pub message: String,
    pub path: Option<String>,
}

impl AppError {
    pub fn new(code: AppErrorCode, message: impl Into<String>, path: Option<&Path>) -> Self {
        AppError {
            code,
            message: message.into(),
            path: path.map(|p| p.to_string_lossy().into_owned()),
        }
    }

    pub fn from_io(err: &io::Error, path: &Path) -> Self {
        let code = match err.kind() {
            io::ErrorKind::NotFound => AppErrorCode::NotFound,
            io::ErrorKind::PermissionDenied => AppErrorCode::PermissionDenied,
            _ => AppErrorCode::Io,
        };
        AppError::new(code, err.to_string(), Some(path))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialises_as_code_message_path() {
        let e = AppError::from_io(
            &io::Error::from(io::ErrorKind::PermissionDenied),
            Path::new("/x/ü"),
        );
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["code"], "permission_denied");
        assert_eq!(json["path"], "/x/ü");
        assert!(json["message"].is_string());
        let e = AppError::new(AppErrorCode::Internal, "worker gone", None);
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["code"], "internal");
        assert!(json["path"].is_null());
    }
}
