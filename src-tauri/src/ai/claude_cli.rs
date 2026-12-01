//! The provider `claudeCli`: the local Claude CLI as a plain text tool (design 001 E5).
//!
//! The CLI is an agent, and what it is given is foreign text. So it runs
//! - without a shell, in an **empty temp folder**, with the request on stdin,
//! - with `--tools ""` (no built-in tools), `--strict-mcp-config` (no MCP servers),
//!   `--setting-sources ""` (no settings of the user or a project) and our own system prompt,
//! - and it is **ended at once** when its first event (`init`) names a tool or an MCP server
//!   after all – checked on every run, not assumed.
//!
//! What it is given never contains an `@`: the CLI would open the file named after it
//! ([`without_mentions`], review 005).
//!
//! A request with pictures goes in as one line of `stream-json` (`--input-format stream-json`,
//! measured with the CLI 2.1.327: `tools` stays empty, the answer is the same `result`); a
//! request without pictures as plain text. What it prints is hostile like any output: lines
//! are bounded and parsed as JSON; only the text of the final `result` event is used.

use super::{AiProvider, AiRequest};
use crate::error::{AppError, AppErrorCode};
use crate::proc::{self, Cancel, Lines, Run};
use crate::text::{clean_line, new_marker};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

const MAX_LINE: usize = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(900);

pub struct ClaudeCli {
    pub program: PathBuf,
    /// A model id for `--model` (checked by the settings), or none for the CLI's default.
    pub model: Option<String>,
    pub child_env: Vec<(String, String)>,
}

/// The text as the CLI may get it. The CLI opens every file its prompt names as `@path` and
/// sends what is in it along – as plain text and as `stream-json`, with all tools off
/// (measured with 2.1.327). A subtitle or a title must never choose a file of this machine,
/// so no `@` reaches the CLI: each becomes the full-width sign `＠`, which reads the same and
/// starts nothing.
pub fn without_mentions(text: &str) -> String {
    text.replace('@', "＠")
}

/// What goes to the CLI's stdin: the text – or, with pictures, one user message as a line of
/// `stream-json` (the pictures first, each with its label, then the text). Never with an `@`
/// ([`without_mentions`]).
pub fn input(request: &AiRequest) -> Vec<u8> {
    let text = without_mentions(&request.text);
    if request.images.is_empty() {
        return text.into_bytes();
    }
    let mut content = super::picture_blocks(request);
    for block in &mut content {
        if let Some(label) = block.get("text").and_then(Value::as_str) {
            block["text"] = Value::String(without_mentions(label));
        }
    }
    content.push(serde_json::json!({ "type": "text", "text": text }));
    let mut line = serde_json::json!({
        "type": "user",
        "message": { "role": "user", "content": content },
    })
    .to_string()
    .into_bytes();
    line.push(b'\n');
    line
}

/// The arguments: everything that could give the model a tool is switched off. `pictures`:
/// stdin is a line of `stream-json` ([`input`]).
pub fn args(system: &str, model: Option<&str>, pictures: bool) -> Vec<String> {
    let mut a: Vec<String> = [
        "-p",
        "--tools",
        "",
        "--strict-mcp-config",
        "--setting-sources",
        "",
        "--no-session-persistence",
        "--output-format",
        "stream-json",
        "--verbose",
        "--system-prompt",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    a.push(system.to_string());
    if pictures {
        a.push("--input-format".into());
        a.push("stream-json".into());
    }
    if let Some(m) = model.filter(|m| crate::settings::valid_model(m)) {
        a.push("--model".into());
        a.push(m.to_string());
    }
    a
}

/// What one line of the CLI's output means.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// The first event: are there really no tools?
    Init {
        safe: bool,
    },
    Result(Result<String, String>),
    Other,
}

pub fn parse_event(line: &str) -> Event {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Event::Other;
    };
    let empty = |key: &str| {
        v.get(key)
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    };
    match (
        v.get("type").and_then(Value::as_str),
        v.get("subtype").and_then(Value::as_str),
    ) {
        (Some("system"), Some("init")) => Event::Init {
            // a missing list is not an empty list
            safe: empty("tools") && empty("mcp_servers"),
        },
        (Some("result"), _) => {
            let text = v.get("result").and_then(Value::as_str).unwrap_or("");
            if v.get("is_error").and_then(Value::as_bool) == Some(false) && !text.trim().is_empty()
            {
                Event::Result(Ok(text.to_string()))
            } else {
                Event::Result(Err(clean_line(text, 300)))
            }
        }
        _ => Event::Other,
    }
}

fn fail(code: AppErrorCode, message: impl Into<String>) -> AppError {
    AppError::new(code, message, None)
}

impl AiProvider for ClaudeCli {
    fn id(&self) -> &'static str {
        "claudeCli"
    }

    fn takes_images(&self) -> bool {
        true
    }

    fn complete(&self, request: &AiRequest, cancel: &Cancel) -> Result<String, AppError> {
        cancel.check()?;
        // an empty folder of its own: nothing to read, nothing to find
        let dir = std::env::temp_dir().join(format!("keyframe-notes-{}", new_marker()));
        std::fs::create_dir(&dir).map_err(|e| AppError::from_io(&e, &dir))?;
        let args = args(
            &request.system,
            self.model.as_deref(),
            !request.images.is_empty(),
        );
        let stdin = input(request);
        // ends the CLI alone – the job goes on and reports the error
        let step = cancel.child();
        let mut lines = Lines::new(MAX_LINE);
        let mut safe: Option<bool> = None;
        let mut result: Option<Result<String, String>> = None;
        let mut take = |line: &str| match parse_event(line) {
            Event::Init { safe: s } => {
                // once unsafe, always unsafe – also when a later event names a tool
                safe = Some(safe.unwrap_or(true) && s);
                if !s {
                    step.cancel();
                }
            }
            // an answer before the check is no answer
            Event::Result(r) if safe == Some(true) => result = Some(r),
            Event::Result(_) => step.cancel(),
            Event::Other => {}
        };
        let ran = proc::run(
            &Run {
                program: &self.program,
                args: &args,
                cwd: &dir,
                env: &self.child_env,
                stdin: Some(&stdin),
                timeout: Some(TIMEOUT),
            },
            &step,
            &mut |bytes| lines.push(bytes, &mut take),
        );
        lines.finish(&mut take);
        let _ = std::fs::remove_dir_all(&dir);
        // the job itself was cancelled
        cancel.check()?;
        if safe == Some(false) || (safe.is_none() && step.is_cancelled()) {
            return Err(fail(
                AppErrorCode::AiUnsafeCli,
                "The Claude CLI reported tools or MCP servers, or answered before saying what it has",
            ));
        }
        let done = ran?;
        match result {
            Some(Ok(text)) => Ok(text),
            Some(Err(message)) => Err(fail(
                AppErrorCode::AiFailed,
                format!("The Claude CLI reported an error: {message}"),
            )),
            None if safe.is_none() => Err(fail(
                AppErrorCode::AiUnsafeCli,
                "The Claude CLI did not say which tools it has",
            )),
            None => Err(fail(
                AppErrorCode::AiFailed,
                format!(
                    "The Claude CLI gave no answer: {}",
                    crate::ytdlp::error_text(&done.stderr)
                ),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_could_give_the_model_a_tool_is_off() {
        let a = args("Du bist ein Textwerkzeug.", Some("claude-opus-5-5"), false);
        assert_eq!(
            a,
            [
                "-p",
                "--tools",
                "",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--no-session-persistence",
                "--output-format",
                "stream-json",
                "--verbose",
                "--system-prompt",
                "Du bist ein Textwerkzeug.",
                "--model",
                "claude-opus-5-5"
            ]
        );
        for never in [
            "--dangerously-skip-permissions",
            "--allow-dangerously-skip-permissions",
            "--add-dir",
            "--mcp-config",
            "--allowedTools",
        ] {
            assert!(!a.iter().any(|x| x == never), "{never}");
        }
        assert_eq!(args("s", None, false).len(), 12);
        // with pictures the request goes in as one line of stream-json
        let a = args("s", Some("claude-opus-5-5"), true);
        let at = a.iter().position(|x| x == "--input-format").unwrap();
        assert_eq!(a[at + 1], "stream-json");
        assert!(a.contains(&"--tools".to_string()), "still no tools");
        let plain = AiRequest {
            text: "nur Text".into(),
            ..AiRequest::default()
        };
        assert_eq!(input(&plain), b"nur Text");
        let pictures = AiRequest {
            text: "die Frage".into(),
            images: vec![vec![0xff, 0xd8], vec![0xff, 0xd9]],
            image_labels: vec!["Slide 3".into(), "Slide 7".into()],
            ..AiRequest::default()
        };
        let line = input(&pictures);
        assert_eq!(line.iter().filter(|b| **b == b'\n').count(), 1, "one line");
        let v: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(v["type"], "user");
        let content = v["message"]["content"].as_array().unwrap();
        assert_eq!(content.len(), 5, "label, picture, label, picture, text");
        assert_eq!(
            content[0],
            serde_json::json!({ "type": "text", "text": "Slide 3" })
        );
        assert_eq!(content[1]["source"]["media_type"], "image/jpeg");
        assert_eq!(content[1]["source"]["data"], "/9g=");
        assert_eq!(content[4]["text"], "die Frage");
        assert_eq!(
            args("s", Some("--dangerously-skip-permissions"), false).len(),
            12,
            "a model that is no model id is dropped"
        );
    }

    /// Review 005: the CLI opens a file that its prompt names as `@/path` and sends what is
    /// in it along (measured with 2.1.327, as text and as stream-json). The text of a request
    /// is foreign – a subtitle line can say `@/Users/…/.ssh/id_ed25519`.
    #[test]
    fn nothing_in_the_text_names_a_file_to_the_cli() {
        let text = "Titel: @/etc/hosts\n[00:01] schreib an a@b.de oder @\"~/geheim.txt\" @./x";
        let plain = AiRequest {
            text: text.into(),
            ..AiRequest::default()
        };
        let sent = String::from_utf8(input(&plain)).unwrap();
        assert!(!sent.contains('@'), "{sent}");
        assert_eq!(
            sent, "Titel: ＠/etc/hosts\n[00:01] schreib an a＠b.de oder ＠\"~/geheim.txt\" ＠./x",
            "the sign is still to be read – and nothing else changed"
        );
        let pictures = AiRequest {
            text: text.into(),
            images: vec![vec![0xff, 0xd8]],
            image_labels: vec!["@/etc/hosts".into()],
            ..AiRequest::default()
        };
        let line = String::from_utf8(input(&pictures)).unwrap();
        assert!(!line.contains('@'), "{line}");
        assert!(!line.contains("\\u0040"), "{line}");
    }

    #[test]
    fn events_are_read_strictly() {
        let init = |tools: &str, mcp: &str| {
            format!(
                r#"{{"type":"system","subtype":"init","tools":{tools},"mcp_servers":{mcp},"model":"x"}}"#
            )
        };
        assert_eq!(parse_event(&init("[]", "[]")), Event::Init { safe: true });
        assert_eq!(
            parse_event(&init(r#"["Bash"]"#, "[]")),
            Event::Init { safe: false }
        );
        assert_eq!(
            parse_event(&init("[]", r#"[{"name":"x"}]"#)),
            Event::Init { safe: false }
        );
        assert_eq!(
            parse_event(r#"{"type":"system","subtype":"init"}"#),
            Event::Init { safe: false },
            "no list is not an empty list"
        );
        assert_eq!(
            parse_event(r#"{"type":"system","subtype":"init","tools":"none","mcp_servers":[]}"#),
            Event::Init { safe: false }
        );
        assert_eq!(
            parse_event(
                r#"{"type":"result","subtype":"success","is_error":false,"result":"Antwort"}"#
            ),
            Event::Result(Ok("Antwort".into()))
        );
        assert_eq!(
            parse_event(r#"{"type":"result","is_error":true,"result":"Credit balance\ntoo low"}"#),
            Event::Result(Err("Credit balance too low".into()))
        );
        assert_eq!(
            parse_event(r#"{"type":"result","is_error":false,"result":" "}"#),
            Event::Result(Err(String::new()))
        );
        assert_eq!(parse_event(r#"{"type":"assistant"}"#), Event::Other);
        assert_eq!(parse_event("kein json"), Event::Other);
    }

    #[cfg(unix)]
    mod unix {
        use super::super::*;
        use std::os::unix::fs::PermissionsExt;
        use tempfile::tempdir;

        const INIT_OK: &str = r#"{"type":"system","subtype":"init","tools":[],"mcp_servers":[]}"#;

        fn cli(dir: &std::path::Path, body: &str) -> ClaudeCli {
            let p = dir.join("claude");
            std::fs::write(&p, format!("#!/bin/sh\nhere=$(dirname \"$0\")\n{body}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            ClaudeCli {
                program: p,
                model: None,
                child_env: vec![("PATH".into(), "/usr/bin:/bin".into())],
            }
        }

        fn request() -> AiRequest {
            AiRequest {
                system: "System".into(),
                text: "Die Anfrage\nmit zwei Zeilen".into(),
                max_tokens: 100,
                ..AiRequest::default()
            }
        }

        #[test]
        fn the_request_goes_in_on_stdin_and_the_result_comes_back() {
            let d = tempdir().unwrap();
            let c = cli(
                d.path(),
                &format!(
                    "pwd > \"$here/cwd\"; ls -A | wc -l > \"$here/entries\"; printf '%s\\n' \"$@\" > \"$here/args\"; cat > \"$here/stdin\"\n\
echo '{INIT_OK}'\necho 'noise'\necho '{{\"type\":\"assistant\"}}'\n\
printf '%s\\n' '{{\"type\":\"result\",\"is_error\":false,\"result\":\"## Kernaussage\\n\\nText.\"}}'"
                ),
            );
            let answer = c.complete(&request(), &Cancel::new()).unwrap();
            assert_eq!(answer, "## Kernaussage\n\nText.");
            assert_eq!(
                std::fs::read_to_string(d.path().join("stdin")).unwrap(),
                "Die Anfrage\nmit zwei Zeilen"
            );
            let args = std::fs::read_to_string(d.path().join("args")).unwrap();
            assert!(args.starts_with("-p\n--tools\n\n--strict-mcp-config\n"));
            // it ran in an empty folder of its own, which is gone again
            let cwd = std::fs::read_to_string(d.path().join("cwd")).unwrap();
            assert!(cwd.contains("keyframe-notes-KN"));
            assert_eq!(
                std::fs::read_to_string(d.path().join("entries"))
                    .unwrap()
                    .trim(),
                "0"
            );
            assert!(!std::path::Path::new(cwd.trim()).exists());
            assert_eq!((c.id(), c.takes_images()), ("claudeCli", true));
        }

        /// Review 005: a request with pictures takes the same way – one line on stdin, the
        /// same switches, the same check of the first event.
        #[test]
        fn a_request_with_pictures_is_one_line_and_checked_like_any_other() {
            let d = tempdir().unwrap();
            let with_pictures = AiRequest {
                images: vec![vec![0xff, 0xd8], vec![0xff, 0xd9]],
                image_labels: vec!["Slide 1".into(), "Slide 2".into()],
                ..request()
            };
            let c = cli(
                d.path(),
                &format!(
                    "printf '%s\\n' \"$@\" > \"$here/args\"; cat > \"$here/stdin\"\n\
echo '{INIT_OK}'\n\
printf '%s\\n' '{{\"type\":\"result\",\"is_error\":false,\"result\":\"ok\"}}'"
                ),
            );
            assert_eq!(c.complete(&with_pictures, &Cancel::new()).unwrap(), "ok");
            let args = std::fs::read_to_string(d.path().join("args")).unwrap();
            assert!(args.starts_with("-p\n--tools\n\n--strict-mcp-config\n"));
            assert!(args.contains("\n--input-format\nstream-json\n"));
            let stdin = std::fs::read_to_string(d.path().join("stdin")).unwrap();
            assert_eq!(stdin.matches('\n').count(), 1, "one line");
            let v: Value = serde_json::from_str(&stdin).unwrap();
            assert_eq!(v["message"]["content"].as_array().unwrap().len(), 5);
            // a CLI that has tools after all is ended – with pictures as without
            let c = cli(
                d.path(),
                "cat > /dev/null\necho '{\"type\":\"system\",\"subtype\":\"init\",\"tools\":[\"Read\"],\"mcp_servers\":[]}'\nsleep 30\n\
echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"zu spät\"}'",
            );
            let start = std::time::Instant::now();
            assert_eq!(
                c.complete(&with_pictures, &Cancel::new()).unwrap_err().code,
                AppErrorCode::AiUnsafeCli
            );
            assert!(start.elapsed() < Duration::from_secs(10));
        }

        #[test]
        fn a_cli_with_tools_is_ended_at_once() {
            let d = tempdir().unwrap();
            let c = cli(
                d.path(),
                "cat > /dev/null\necho '{\"type\":\"system\",\"subtype\":\"init\",\"tools\":[\"Bash\",\"Read\"],\"mcp_servers\":[]}'\nsleep 30\n\
echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"zu spät\"}'",
            );
            let start = std::time::Instant::now();
            let e = c.complete(&request(), &Cancel::new()).unwrap_err();
            assert_eq!(e.code, AppErrorCode::AiUnsafeCli);
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "it was not waited for"
            );
            // review 001 #9: tools that show up in a later "init" are as bad as in the first
            let later = r#"{"type":"system","subtype":"init","tools":["Bash"],"mcp_servers":[]}"#;
            let c = cli(
                d.path(),
                &format!("cat > /dev/null\necho '{INIT_OK}'\necho '{later}'\nsleep 30"),
            );
            assert_eq!(
                c.complete(&request(), &Cancel::new()).unwrap_err().code,
                AppErrorCode::AiUnsafeCli
            );
            // an answer without the first event is not trusted either
            let c = cli(
                d.path(),
                "cat > /dev/null\necho '{\"type\":\"result\",\"is_error\":false,\"result\":\"ohne init\"}'",
            );
            assert_eq!(
                c.complete(&request(), &Cancel::new()).unwrap_err().code,
                AppErrorCode::AiUnsafeCli
            );
        }

        #[test]
        fn errors_of_the_cli_and_a_cancel() {
            let d = tempdir().unwrap();
            let c = cli(
                d.path(),
                &format!(
                    "cat > /dev/null\necho '{INIT_OK}'\necho '{{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in\"}}'"
                ),
            );
            let e = c.complete(&request(), &Cancel::new()).unwrap_err();
            assert_eq!(
                (e.code, e.message.as_str()),
                (
                    AppErrorCode::AiFailed,
                    "The Claude CLI reported an error: Not logged in"
                )
            );
            let c = cli(
                d.path(),
                &format!("cat > /dev/null\necho '{INIT_OK}'\necho 'ERROR: boom' >&2\nexit 1"),
            );
            let e = c.complete(&request(), &Cancel::new()).unwrap_err();
            assert_eq!(e.message, "The Claude CLI gave no answer: ERROR: boom");
            let c = cli(d.path(), "cat > /dev/null\nexit 0");
            assert_eq!(
                c.complete(&request(), &Cancel::new()).unwrap_err().code,
                AppErrorCode::AiUnsafeCli
            );
            let c = cli(
                d.path(),
                &format!("cat > /dev/null\necho '{INIT_OK}'\nsleep 30"),
            );
            let cancel = Cancel::new();
            let c2 = cancel.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                c2.cancel();
            });
            assert_eq!(
                c.complete(&request(), &cancel).unwrap_err().code,
                AppErrorCode::Cancelled
            );
            let gone = ClaudeCli {
                program: d.path().join("nicht-da"),
                model: None,
                child_env: vec![],
            };
            assert_eq!(
                gone.complete(&request(), &Cancel::new()).unwrap_err().code,
                AppErrorCode::ToolMissing
            );
        }
    }
}
