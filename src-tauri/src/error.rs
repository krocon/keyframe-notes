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
    /// Not a URL we hand to yt-dlp (not http/https, credentials inside, too long …).
    InvalidUrl,
    /// The target name is no single, safe folder name.
    InvalidTargetName,
    /// Two rows of the list have the same target name (also when only the case differs).
    DuplicateTargetName,
    /// The folder exists and is not ours: no manifest with the same URL in it. Never touched.
    TargetExists,
    /// The TARGET folder does not exist or is no folder.
    TargetDirMissing,
    /// yt-dlp or ffmpeg was not found (or does not answer).
    ToolMissing,
    /// More rows, lines or bytes than a command accepts.
    TooMany,
    /// A job runs already – one at a time.
    JobBusy,
    /// The user cancelled.
    Cancelled,
    /// yt-dlp ended with an error while downloading the video.
    DownloadFailed,
    /// The site asks for a sign-in (YouTube's bot check among them): yt-dlp needs the cookies
    /// of a browser the user names.
    SignInRequired,
    /// yt-dlp found no cookie store of the chosen browser: not installed, or the system does
    /// not let this app read the data of other apps.
    CookiesUnreadable,
    /// The subtitles could not be loaded or read.
    SubtitlesFailed,
    /// The local speech recogniser (whisper.cpp) failed, or its model cannot be used.
    TranscribeFailed,
    /// ffmpeg failed while looking for or writing the slides.
    SlidesFailed,
    /// `keyframe-notes.json` is broken or too large – left as it is.
    ManifestInvalid,
    /// `keyframe-notes.json` was written by a newer version of the app.
    ManifestNewer,
    /// The settings (or the production rules) are invalid, too large or from a newer version.
    InvalidSettings,
    /// The keychain of the system cannot be used.
    KeychainUnavailable,
    /// No API key is stored for the chosen AI provider.
    AiKeyMissing,
    /// The AI provider answered with an error (or not at all).
    AiFailed,
    /// The AI provider declined the request.
    AiRefused,
    /// The answer of the AI was cut off at the token limit.
    AiTruncated,
    /// The transcript is too long for one request – nothing is cut silently.
    AiTooLarge,
    /// The Claude CLI reported tools or MCP servers – it is not run with foreign text.
    AiUnsafeCli,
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
