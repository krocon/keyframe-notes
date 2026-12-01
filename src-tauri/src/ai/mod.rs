//! The AI stages. One ability only: text (and optionally pictures) in, text out – no tools.
//! What a provider answers is text for a `.md` file and nothing else: never a path, an
//! argument, a command or markup for the window.

pub mod anthropic;
pub mod claude_cli;
pub mod request;

use crate::error::AppError;
use crate::proc::Cancel;

/// One request. `text` already holds everything foreign between two marker lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiRequest {
    pub system: String,
    pub text: String,
    /// JPEG pictures, in their order.
    pub images: Vec<Vec<u8>>,
    pub max_tokens: u32,
}

/// Somebody who answers a request. Waiting ends when `cancel` is cancelled.
pub trait AiProvider: Send + Sync {
    /// The name for the manifest (`anthropic`, `claudeCli` …).
    fn id(&self) -> &'static str;
    /// Whether pictures can be sent along.
    fn takes_images(&self) -> bool;
    fn complete(&self, request: &AiRequest, cancel: &Cancel) -> Result<String, AppError>;
}

/// A provider with fixed answers, for tests: it answers the requests in order and
/// remembers what it was asked.
pub struct FixedProvider {
    pub answers: std::sync::Mutex<Vec<Result<String, AppError>>>,
    pub asked: std::sync::Mutex<Vec<AiRequest>>,
    pub images: bool,
}

impl FixedProvider {
    pub fn new(answers: Vec<Result<String, AppError>>) -> Self {
        FixedProvider {
            answers: std::sync::Mutex::new(answers),
            asked: std::sync::Mutex::new(Vec::new()),
            images: true,
        }
    }
}

impl AiProvider for FixedProvider {
    fn id(&self) -> &'static str {
        "fixed"
    }

    fn takes_images(&self) -> bool {
        self.images
    }

    fn complete(&self, request: &AiRequest, _: &Cancel) -> Result<String, AppError> {
        self.asked.lock().unwrap().push(request.clone());
        let mut answers = self.answers.lock().unwrap();
        if answers.is_empty() {
            return Err(AppError::new(
                crate::error::AppErrorCode::AiFailed,
                "no answer left",
                None,
            ));
        }
        answers.remove(0)
    }
}
