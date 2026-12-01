//! The provider `anthropic`: the Messages API over HTTPS – text and pictures in, text out,
//! no tools. Facts from the documentation of 2026-12-01 (design 001 §4):
//! `POST /v1/messages` with `x-api-key`, `anthropic-version: 2026-10-21`; no sampling
//! parameters (a 400 since this version); thinking is adaptive by default; a model may
//! decline (`stop_reason: "refusal"`, HTTP 200).
//!
//! The answer is hostile like everything from the network: bounded, parsed as JSON, and of
//! an error only its type and the start of its message are kept. The key leaves this module
//! only in the header of the request. TLS is checked by the system
//! (`rustls-platform-verifier`), as in Files and Folders (`update_check.rs`).

use super::{AiProvider, AiRequest};
use crate::error::{AppError, AppErrorCode};
use crate::proc::{Cancel, cancelled};
use crate::secrets::Secret;
use crate::text::clean_line;
use base64::Engine;
use serde_json::{Value, json};
use std::time::Duration;

pub const API_URL: &str = "https://api.anthropic.com/v1/messages";
pub const API_VERSION: &str = "2026-10-21";
pub const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
pub const MAX_BODY: usize = 2 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(600);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const RETRIES: usize = 2;

pub struct Anthropic {
    pub url: String,
    /// False only in tests (a local server).
    pub https_only: bool,
    pub key: Secret,
    pub model: String,
    /// Let another model answer when the chosen one declines.
    pub fallbacks: bool,
    pub app_version: String,
}

/// The models that take the server-side fallback.
fn takes_fallbacks(model: &str) -> bool {
    ["claude-opus-5", "claude-sonnet-5-5", "claude-fable-5"]
        .iter()
        .any(|p| model.starts_with(p))
}

/// The body of the request.
pub fn body(request: &AiRequest, model: &str, fallbacks: bool) -> Value {
    let mut content: Vec<Value> = request
        .images
        .iter()
        .map(|jpeg| {
            json!({ "type": "image", "source": {
                "type": "base64",
                "media_type": "image/jpeg",
                "data": base64::engine::general_purpose::STANDARD.encode(jpeg),
            }})
        })
        .collect();
    content.push(json!({ "type": "text", "text": request.text }));
    let mut b = json!({
        "model": model,
        "max_tokens": request.max_tokens,
        "system": request.system,
        "messages": [{ "role": "user", "content": content }],
    });
    if fallbacks && takes_fallbacks(model) {
        b["fallbacks"] = json!("default");
    }
    b
}

fn fail(code: AppErrorCode, message: impl Into<String>) -> AppError {
    AppError::new(code, message, None)
}

/// What an answer means.
#[derive(Debug, PartialEq)]
pub enum Answer {
    Text(String),
    /// Try again later (429, 5xx).
    Retry(AppError),
    Error(AppError),
}

/// Reads an answer of the API.
pub fn read_answer(status: u16, bytes: &[u8]) -> Answer {
    let json: Option<Value> = serde_json::from_slice(bytes).ok();
    if status != 200 {
        let (kind, message) = json
            .as_ref()
            .and_then(|j| j.get("error"))
            .map(|e| {
                (
                    e.get("type").and_then(Value::as_str).unwrap_or("error"),
                    e.get("message").and_then(Value::as_str).unwrap_or(""),
                )
            })
            .unwrap_or(("error", ""));
        let e = fail(
            AppErrorCode::AiFailed,
            clean_line(&format!("HTTP {status} {kind}: {message}"), 300),
        );
        return if status == 429 || status >= 500 {
            Answer::Retry(e)
        } else {
            Answer::Error(e)
        };
    }
    let Some(json) = json else {
        return Answer::Error(fail(AppErrorCode::AiFailed, "The answer is no JSON"));
    };
    match json.get("stop_reason").and_then(Value::as_str) {
        Some("refusal") => {
            let category = json
                .get("stop_details")
                .and_then(|d| d.get("category"))
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            return Answer::Error(fail(
                AppErrorCode::AiRefused,
                clean_line(&format!("The model declined (category: {category})"), 300),
            ));
        }
        Some("max_tokens") => {
            return Answer::Error(fail(
                AppErrorCode::AiTruncated,
                "The answer was cut off at the token limit",
            ));
        }
        _ => {}
    }
    let text: String = json
        .get("content")
        .and_then(Value::as_array)
        .map(|blocks| {
            blocks
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    if text.trim().is_empty() {
        Answer::Error(fail(AppErrorCode::AiFailed, "The answer has no text"))
    } else {
        Answer::Text(text)
    }
}

fn tls_config() -> Result<rustls::ClientConfig, AppError> {
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let verifier = rustls_platform_verifier::Verifier::new(provider.clone())
        .map_err(|e| fail(AppErrorCode::AiFailed, format!("TLS: {e}")))?;
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| fail(AppErrorCode::AiFailed, format!("TLS: {e}")))?
        .dangerous()
        // the platform verifier is the normal check of the system, nothing is relaxed
        .with_custom_certificate_verifier(std::sync::Arc::new(verifier))
        .with_no_client_auth())
}

fn net_error(e: &reqwest::Error) -> AppError {
    // only the kind – no URL, no details
    let kind = if e.is_timeout() {
        "timeout"
    } else if e.is_connect() {
        "no connection"
    } else {
        "network error"
    };
    fail(
        AppErrorCode::AiFailed,
        format!("The provider could not be reached: {kind}"),
    )
}

impl Anthropic {
    fn client(&self) -> Result<reqwest::Client, AppError> {
        let mut b = reqwest::Client::builder()
            .tls_backend_preconfigured(tls_config()?)
            .https_only(self.https_only)
            .timeout(TIMEOUT)
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(format!("keyframe-notes/{}", self.app_version));
        if !self.https_only {
            b = b.no_proxy();
        }
        b.build()
            .map_err(|e| fail(AppErrorCode::AiFailed, format!("HTTP client: {e}")))
    }

    /// One request: status, `retry-after` in seconds, and the bounded body.
    async fn send(
        &self,
        client: &reqwest::Client,
        body: &Value,
    ) -> Result<(u16, Option<u64>, Vec<u8>), AppError> {
        let mut req = client
            .post(&self.url)
            .header("x-api-key", self.key.expose())
            .header("anthropic-version", API_VERSION)
            .header(reqwest::header::CONTENT_TYPE, "application/json");
        if body.get("fallbacks").is_some() {
            req = req.header("anthropic-beta", FALLBACK_BETA);
        }
        let bytes =
            serde_json::to_vec(body).map_err(|e| fail(AppErrorCode::Internal, e.to_string()))?;
        let mut resp = req.body(bytes).send().await.map_err(|e| net_error(&e))?;
        let status = resp.status().as_u16();
        let retry_after = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        let mut out = Vec::new();
        while let Some(chunk) = resp.chunk().await.map_err(|e| net_error(&e))? {
            if out.len() + chunk.len() > MAX_BODY {
                return Err(fail(AppErrorCode::AiFailed, "The answer is too large"));
            }
            out.extend_from_slice(&chunk);
        }
        Ok((status, retry_after, out))
    }

    async fn ask(&self, request: &AiRequest, retry_base: Duration) -> Result<String, AppError> {
        let client = self.client()?;
        let body = body(request, &self.model, self.fallbacks);
        let mut attempt = 0;
        loop {
            let (status, retry_after, bytes) = self.send(&client, &body).await?;
            match read_answer(status, &bytes) {
                Answer::Text(t) => return Ok(t),
                Answer::Error(e) => return Err(e),
                Answer::Retry(e) if attempt >= RETRIES => return Err(e),
                Answer::Retry(_) => {
                    attempt += 1;
                    let wait = retry_after
                        .map(Duration::from_secs)
                        .unwrap_or(retry_base * (3 * attempt as u32 - 2))
                        .min(Duration::from_secs(30));
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }

    /// Asks and waits – for the answer or for the cancel, whichever comes first.
    pub fn complete_with(
        &self,
        request: &AiRequest,
        cancel: &Cancel,
        retry_base: Duration,
    ) -> Result<String, AppError> {
        cancel.check()?;
        tauri::async_runtime::block_on(async {
            tokio::select! {
                answer = self.ask(request, retry_base) => answer,
                () = async {
                    while !cancel.is_cancelled() {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                } => Err(cancelled()),
            }
        })
    }
}

impl AiProvider for Anthropic {
    fn id(&self) -> &'static str {
        "anthropic"
    }

    fn takes_images(&self) -> bool {
        true
    }

    fn complete(&self, request: &AiRequest, cancel: &Cancel) -> Result<String, AppError> {
        self.complete_with(request, cancel, Duration::from_secs(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    fn request(images: usize) -> AiRequest {
        AiRequest {
            system: "System".into(),
            text: "Text mit Ümlaut".into(),
            images: (0..images).map(|i| vec![0xff, 0xd8, i as u8]).collect(),
            max_tokens: 16_000,
        }
    }

    #[test]
    fn the_body_of_a_request() {
        let b = body(&request(2), "claude-opus-5-5", true);
        assert_eq!(b["model"], "claude-opus-5-5");
        assert_eq!(b["max_tokens"], 16_000);
        assert_eq!(b["system"], "System");
        assert_eq!(b["fallbacks"], "default");
        let content = b["messages"][0]["content"].as_array().unwrap();
        assert_eq!(content.len(), 3, "the pictures first, then the text");
        assert_eq!(content[0]["source"]["media_type"], "image/jpeg");
        assert_eq!(content[1]["source"]["data"], "/9gB");
        assert_eq!(
            content[2],
            json!({ "type": "text", "text": "Text mit Ümlaut" })
        );
        // nothing the current API version rejects, and no tools
        for never in [
            "temperature",
            "top_p",
            "top_k",
            "thinking",
            "tools",
            "tool_choice",
            "stream",
        ] {
            assert!(b.get(never).is_none(), "{never}");
        }
        assert!(
            body(&request(0), "claude-opus-5-5", false)
                .get("fallbacks")
                .is_none()
        );
        assert!(
            body(&request(0), "claude-haiku-5-5", true)
                .get("fallbacks")
                .is_none()
        );
        assert_eq!(
            body(&request(0), "claude-sonnet-5-5", true)["fallbacks"],
            "default"
        );
    }

    #[test]
    fn answers_are_read_defensively() {
        let ok = br#"{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"Hallo "},{"type":"text","text":"Welt"}],"stop_reason":"end_turn"}"#;
        assert_eq!(read_answer(200, ok), Answer::Text("Hallo Welt".into()));
        let code = |a: Answer| match a {
            Answer::Error(e) => (e.code, e.message),
            other => panic!("{other:?}"),
        };
        let refused = br#"{"content":[],"stop_reason":"refusal","stop_details":{"type":"refusal","category":"cyber"}}"#;
        assert_eq!(
            code(read_answer(200, refused)),
            (
                AppErrorCode::AiRefused,
                "The model declined (category: cyber)".into()
            )
        );
        let cut = br#"{"content":[{"type":"text","text":"halb"}],"stop_reason":"max_tokens"}"#;
        assert_eq!(code(read_answer(200, cut)).0, AppErrorCode::AiTruncated);
        assert_eq!(code(read_answer(200, b"<html>")).0, AppErrorCode::AiFailed);
        assert_eq!(
            code(read_answer(
                200,
                br#"{"content":[{"type":"text","text":"  "}]}"#
            ))
            .0,
            AppErrorCode::AiFailed
        );
        let bad = br#"{"type":"error","error":{"type":"invalid_request_error","message":"model: not found\n\u001b[31m"},"request_id":"req_1"}"#;
        assert_eq!(
            code(read_answer(400, bad)),
            (
                AppErrorCode::AiFailed,
                "HTTP 400 invalid_request_error: model: not found [31m".into()
            )
        );
        assert_eq!(code(read_answer(401, b"")).1, "HTTP 401 error:");
        for status in [429, 500, 529] {
            assert!(
                matches!(read_answer(status, b"{}"), Answer::Retry(_)),
                "{status}"
            );
        }
        let long = format!(
            r#"{{"error":{{"type":"x","message":"{}"}}}}"#,
            "a".repeat(2000)
        );
        assert_eq!(
            code(read_answer(400, long.as_bytes())).1.chars().count(),
            301
        );
    }

    /// A tiny HTTP server: answers the requests in order and keeps what it was sent.
    fn server(answers: Vec<(u16, &'static str, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/messages", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            for (status, extra, body) in answers {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buf).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    data.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&data);
                    if let Some(head_end) = text.find("\r\n\r\n") {
                        let len = text[..head_end]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if data.len() >= head_end + 4 + len {
                            break;
                        }
                    }
                }
                seen2
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&data).into_owned());
                let _ = stream.write_all(
                    format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes(),
                );
            }
        });
        (url, seen)
    }

    fn provider(url: String) -> Anthropic {
        Anthropic {
            url,
            https_only: false,
            key: Secret::new("sk-test-geheim"),
            model: "claude-opus-5-5".into(),
            fallbacks: true,
            app_version: "0.1.0".into(),
        }
    }

    const OK: &str = r#"{"content":[{"type":"text","text":"Antwort"}],"stop_reason":"end_turn"}"#;

    #[test]
    fn a_request_goes_out_with_the_right_headers_and_comes_back_as_text() {
        let (url, seen) = server(vec![(200, "", OK.into())]);
        let p = provider(url);
        let answer = p
            .complete_with(&request(1), &Cancel::new(), Duration::from_millis(10))
            .unwrap();
        assert_eq!(answer, "Antwort");
        let sent = seen.lock().unwrap();
        let (head, body_text) = sent[0].split_once("\r\n\r\n").unwrap();
        let head = head.to_ascii_lowercase();
        assert!(head.starts_with("post /v1/messages http/1.1"));
        assert!(head.contains("x-api-key: sk-test-geheim"));
        assert!(head.contains("anthropic-version: 2026-10-21"));
        assert!(head.contains("anthropic-beta: server-side-fallback-2026-07-01"));
        assert!(head.contains("content-type: application/json"));
        assert!(head.contains("user-agent: keyframe-notes/0.1.0"));
        let sent_body: Value = serde_json::from_str(body_text).unwrap();
        assert_eq!(sent_body, body(&request(1), "claude-opus-5-5", true));
        assert!(
            !body_text.contains("sk-test-geheim"),
            "the key is only in the header"
        );
        assert_eq!((p.id(), p.takes_images()), ("anthropic", true));
    }

    #[test]
    fn overload_is_tried_again_and_a_plain_error_is_not() {
        let overloaded =
            r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        let (url, seen) = server(vec![
            (529, "", overloaded.into()),
            (429, "retry-after: 0\r\n", "{}".into()),
            (200, "", OK.into()),
        ]);
        let answer =
            provider(url).complete_with(&request(0), &Cancel::new(), Duration::from_millis(10));
        assert_eq!(answer.unwrap(), "Antwort");
        assert_eq!(seen.lock().unwrap().len(), 3);
        // three times overloaded: the error comes back
        let (url, seen) = server(vec![
            (529, "", overloaded.into()),
            (529, "", overloaded.into()),
            (529, "", overloaded.into()),
        ]);
        let e = provider(url)
            .complete_with(&request(0), &Cancel::new(), Duration::from_millis(10))
            .unwrap_err();
        assert_eq!(e.message, "HTTP 529 overloaded_error: Overloaded");
        assert_eq!(seen.lock().unwrap().len(), 3);
        let wrong = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        let (url, seen) = server(vec![(401, "", wrong.into()), (200, "", OK.into())]);
        let e = provider(url)
            .complete_with(&request(0), &Cancel::new(), Duration::from_millis(10))
            .unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            (
                AppErrorCode::AiFailed,
                "HTTP 401 authentication_error: invalid x-api-key"
            )
        );
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn waiting_ends_with_a_cancel_and_nothing_is_reachable_without_a_server() {
        // a server that accepts and never answers
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/messages", listener.local_addr().unwrap());
        let cancel = Cancel::new();
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            c2.cancel();
        });
        let start = std::time::Instant::now();
        let e = provider(url)
            .complete_with(&request(0), &cancel, Duration::from_millis(10))
            .unwrap_err();
        assert_eq!(e.code, AppErrorCode::Cancelled);
        assert!(start.elapsed() < Duration::from_secs(10));
        drop(listener);
        // nothing listens on this port any more
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let e = provider(format!("http://127.0.0.1:{port}/v1/messages"))
            .complete_with(&request(0), &Cancel::new(), Duration::from_millis(10))
            .unwrap_err();
        assert_eq!(e.code, AppErrorCode::AiFailed);
        assert!(e.message.starts_with("The provider could not be reached"));
        assert!(
            !e.message.contains("127.0.0.1"),
            "no address in the message"
        );
        // production only talks HTTPS
        let strict = Anthropic {
            https_only: true,
            ..provider("http://127.0.0.1:9/v1/messages".into())
        };
        assert_eq!(
            strict
                .complete_with(&request(0), &Cancel::new(), Duration::from_millis(10))
                .unwrap_err()
                .code,
            AppErrorCode::AiFailed
        );
    }
}
