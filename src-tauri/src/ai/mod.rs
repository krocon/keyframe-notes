//! The AI stages. One ability only: text (and optionally pictures) in, text out – no tools.
//! What a provider answers is text for a `.md` file and nothing else: never a path, an
//! argument, a command or markup for the window.

pub mod anthropic;
pub mod claude_cli;
pub mod request;

use crate::error::AppError;
use crate::proc::Cancel;

/// What a request is for – so a provider for tests can answer each kind with its own text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Purpose {
    #[default]
    Summary,
    Remake,
    /// Sort the slides: the answer is JSON.
    SlideReview,
    VisualStyle,
}

/// One request. `text` already holds everything foreign between two marker lines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AiRequest {
    pub purpose: Purpose,
    pub system: String,
    pub text: String,
    /// JPEG pictures, in their order.
    pub images: Vec<Vec<u8>>,
    /// A line in front of each picture (`Slide 12`) – as many as pictures, or none. With many
    /// pictures a model loses count; the label says which is which.
    pub image_labels: Vec<String>,
    pub max_tokens: u32,
}

/// The pictures of a request as content blocks of the Messages API (also what the Claude CLI
/// reads as `stream-json`): each picture, with its label in front when every picture has one.
pub fn picture_blocks(request: &AiRequest) -> Vec<serde_json::Value> {
    use base64::Engine;
    let labelled = request.image_labels.len() == request.images.len();
    let mut blocks = Vec::new();
    for (i, jpeg) in request.images.iter().enumerate() {
        if labelled {
            blocks.push(serde_json::json!({ "type": "text", "text": request.image_labels[i] }));
        }
        blocks.push(serde_json::json!({ "type": "image", "source": {
            "type": "base64",
            "media_type": "image/jpeg",
            "data": base64::engine::general_purpose::STANDARD.encode(jpeg),
        }}));
    }
    blocks
}

/// Somebody who answers a request. Waiting ends when `cancel` is cancelled.
pub trait AiProvider: Send + Sync {
    /// The name for the manifest (`anthropic`, `claudeCli` …).
    fn id(&self) -> &'static str;
    /// Whether pictures can be sent along.
    fn takes_images(&self) -> bool;
    fn complete(&self, request: &AiRequest, cancel: &Cancel) -> Result<String, AppError>;
}

/// A provider with fixed answers, for tests. The two texts made from the transcript (summary,
/// remake prompt) are answered from `answers` in order and remembered in `asked`; the two
/// stages that only look at pictures have answers of their own – by default one that fits
/// any video – and are remembered in `asked_pictures`.
pub struct FixedProvider {
    pub answers: std::sync::Mutex<Vec<Result<String, AppError>>>,
    pub asked: std::sync::Mutex<Vec<AiRequest>>,
    pub review: std::sync::Mutex<Result<String, AppError>>,
    pub style: std::sync::Mutex<Result<String, AppError>>,
    pub asked_pictures: std::sync::Mutex<Vec<AiRequest>>,
    pub images: bool,
}

/// A visual style with the headings that are asked for (German).
pub const FIXED_STYLE: &str = "## Seitentypen\n\nRuhige Seiten.\n\n## Aufbau einer Seite\n\nVon oben nach unten.\n\n## Farben und Typografie\n\nDunkel, eine Akzentfarbe.\n\n## Bilder und Grafiken\n\nKaum.\n\n## Rhythmus\n\nAlle zehn Sekunden eine neue Seite.\n";

/// Stands for a review that calls every slide it was sent a page (and none a key slide).
pub const FIXED_REVIEW: &str = "<every slide is a page>";

impl FixedProvider {
    pub fn new(answers: Vec<Result<String, AppError>>) -> Self {
        FixedProvider {
            answers: std::sync::Mutex::new(answers),
            asked: std::sync::Mutex::new(Vec::new()),
            // every slide a page: valid for every set of slides
            review: std::sync::Mutex::new(Ok(FIXED_REVIEW.to_string())),
            style: std::sync::Mutex::new(Ok(FIXED_STYLE.to_string())),
            asked_pictures: std::sync::Mutex::new(Vec::new()),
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
        let fixed = match request.purpose {
            Purpose::SlideReview => Some(&self.review),
            Purpose::VisualStyle => Some(&self.style),
            Purpose::Summary | Purpose::Remake => None,
        };
        if let Some(answer) = fixed {
            self.asked_pictures.lock().unwrap().push(request.clone());
            let answer = answer.lock().unwrap().clone();
            if answer.as_deref() == Ok(FIXED_REVIEW) {
                let slides: Vec<String> = request
                    .image_labels
                    .iter()
                    .filter_map(|l| l.strip_prefix("Slide "))
                    .map(|n| format!("{{\"n\":{n},\"kind\":\"slide\"}}"))
                    .collect();
                return Ok(format!("{{\"slides\":[{}]}}", slides.join(",")));
            }
            return answer;
        }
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
