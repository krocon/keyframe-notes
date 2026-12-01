//! Running an external program for a job: no shell, an argument array, a clean environment,
//! its own process group – and a way out. Output is handed on in pieces while it arrives; a
//! cancel or a time limit ends the program with everything it started.
//! The pattern is taken from Files and Folders (`jobs/download.rs`, `jobs/shell.rs`).

use crate::error::{AppError, AppErrorCode};
use crate::platform::process::{GroupChild, spawn_group, spawn_group_with_stdin};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

/// How long a program gets to end after it was asked to (then it is killed).
const TERMINATE_GRACE: Duration = Duration::from_secs(1);
const STDERR_KEEP: usize = 16 * 1024;
/// How long the end of stderr is waited for after the program ended.
const STDERR_WAIT: Duration = Duration::from_secs(2);
const CHUNK: usize = 64 * 1024;

/// The cancel token of a job. A [`Cancel::child`] is cancelled with its parent, and on its own.
#[derive(Debug, Clone, Default)]
pub struct Cancel {
    own: Arc<AtomicBool>,
    parent: Option<Arc<AtomicBool>>,
}

impl Cancel {
    pub fn new() -> Self {
        Cancel::default()
    }

    /// A token for one step: cancelling it leaves the job running.
    pub fn child(&self) -> Cancel {
        Cancel {
            own: Arc::new(AtomicBool::new(false)),
            parent: Some(self.own.clone()),
        }
    }

    pub fn cancel(&self) {
        self.own.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.own.load(Ordering::SeqCst)
            || self
                .parent
                .as_ref()
                .is_some_and(|p| p.load(Ordering::SeqCst))
    }

    /// `Err(cancelled)` once the job was cancelled.
    pub fn check(&self) -> Result<(), AppError> {
        if self.is_cancelled() {
            Err(cancelled())
        } else {
            Ok(())
        }
    }
}

pub fn cancelled() -> AppError {
    AppError::new(AppErrorCode::Cancelled, "Cancelled", None)
}

/// One start of a program.
pub struct Run<'a> {
    pub program: &'a Path,
    pub args: &'a [String],
    /// The working folder.
    pub cwd: &'a Path,
    /// The whole environment of the child – nothing is inherited.
    pub env: &'a [(String, String)],
    /// Bytes for the child's stdin (it is closed afterwards).
    pub stdin: Option<&'a [u8]>,
    pub timeout: Option<Duration>,
}

/// How a program ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    pub success: bool,
    /// The end of what it wrote to stderr (at most 16 KiB) – foreign text, never logged.
    pub stderr: String,
}

/// The environment of a child: only absolute `PATH` folders (a helper is never found in the
/// working folder or through a relative entry), `HOME`, and UTF-8 for Python programs.
pub fn child_env(tool_env: &[(String, String)]) -> Vec<(String, String)> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    let path = tool_env
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| v.clone())
        .or_else(|| std::env::var("PATH").ok())
        .unwrap_or_default();
    let path: Vec<&str> = path
        .split(sep)
        .filter(|d| Path::new(d).is_absolute())
        .collect();
    let mut env = vec![
        ("PATH".to_string(), path.join(&sep.to_string())),
        ("PYTHONUTF8".to_string(), "1".to_string()),
        ("PYTHONIOENCODING".to_string(), "utf-8".to_string()),
        ("LC_ALL".to_string(), "en_US.UTF-8".to_string()),
    ];
    for key in [
        "HOME",
        "USER",
        "LOGNAME",
        "TMPDIR",
        "USERPROFILE",
        "TEMP",
        "TMP",
        "SystemRoot",
        "APPDATA",
        "LOCALAPPDATA",
    ] {
        if let Ok(v) = std::env::var(key) {
            env.push((key.to_string(), v));
        }
    }
    env
}

/// Ends the group: asks, waits a moment, kills, and waits for the child itself.
fn stop(g: &mut GroupChild) {
    g.terminate();
    let until = Instant::now() + TERMINATE_GRACE;
    while Instant::now() < until {
        if matches!(g.child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    g.kill();
    let _ = g.child.wait();
}

/// Runs the program to its end and hands every piece of stdout to `on_stdout`.
pub fn run(
    run: &Run,
    cancel: &Cancel,
    on_stdout: &mut dyn FnMut(&[u8]),
) -> Result<Finished, AppError> {
    cancel.check()?;
    let mut cmd = Command::new(run.program);
    cmd.args(run.args).current_dir(run.cwd).env_clear();
    for (k, v) in run.env {
        cmd.env(k, v);
    }
    let spawned = if run.stdin.is_some() {
        spawn_group_with_stdin(cmd)
    } else {
        spawn_group(cmd)
    };
    let mut g = spawned.map_err(|e| {
        AppError::new(
            AppErrorCode::ToolMissing,
            format!("The program could not be started: {}", e.kind()),
            Some(run.program),
        )
    })?;
    if let (Some(bytes), Some(mut pipe)) = (run.stdin, g.child.stdin.take()) {
        let bytes = bytes.to_vec();
        // its own thread: a child that does not read must not hold us up
        std::thread::spawn(move || {
            let _ = pipe.write_all(&bytes);
        });
    }
    let (tx, rx) = sync_channel::<Vec<u8>>(32);
    if let Some(mut out) = g.child.stdout.take() {
        std::thread::spawn(move || {
            let mut buf = vec![0u8; CHUNK];
            loop {
                match out.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if tx.send(buf[..n].to_vec()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
    }
    // stderr is collected on its own thread and handed over through a channel: a descendant
    // that left the group and keeps the pipe open must not hold the job (review 001 #8)
    let (err_tx, err_rx) = std::sync::mpsc::channel::<Vec<u8>>();
    if let Some(mut err) = g.child.stderr.take() {
        std::thread::spawn(move || {
            let mut kept: Vec<u8> = Vec::new();
            let mut buf = vec![0u8; 8 * 1024];
            while let Ok(n) = err.read(&mut buf) {
                if n == 0 {
                    break;
                }
                kept.extend_from_slice(&buf[..n]);
                if kept.len() > 2 * STDERR_KEEP {
                    kept.drain(..kept.len() - STDERR_KEEP);
                }
            }
            if kept.len() > STDERR_KEEP {
                kept.drain(..kept.len() - STDERR_KEEP);
            }
            let _ = err_tx.send(kept);
        });
    } else {
        drop(err_tx);
    }
    let deadline = run.timeout.map(|t| Instant::now() + t);
    let give_up = |g: &mut GroupChild| -> Option<AppError> {
        if cancel.is_cancelled() {
            stop(g);
            return Some(cancelled());
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            stop(g);
            return Some(AppError::new(
                AppErrorCode::Io,
                "The program took too long",
                Some(run.program),
            ));
        }
        None
    };
    // output while it arrives
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(chunk) => on_stdout(&chunk),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if let Some(e) = give_up(&mut g) {
            return Err(e);
        }
    }
    // stdout is closed: wait for the end
    let status = loop {
        match g.child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                stop(&mut g);
                return Err(AppError::from_io(&e, run.program));
            }
        }
        if let Some(e) = give_up(&mut g) {
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // whatever the program left running ends now
    g.kill();
    let stderr = err_rx.recv_timeout(STDERR_WAIT).unwrap_or_default();
    Ok(Finished {
        success: status.success(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    })
}

/// Collects output as lines. A line longer than `max` bytes is dropped as a whole.
pub struct Lines {
    max: usize,
    buf: Vec<u8>,
    /// The current line is too long: skip up to the next line break.
    skipping: bool,
}

impl Lines {
    pub fn new(max: usize) -> Self {
        Lines {
            max,
            buf: Vec::new(),
            skipping: false,
        }
    }

    /// Feeds bytes; `on_line` gets every complete line (without its line break).
    pub fn push(&mut self, bytes: &[u8], on_line: &mut dyn FnMut(&str)) {
        for &b in bytes {
            if b == b'\n' {
                if !self.skipping {
                    let line = String::from_utf8_lossy(&self.buf);
                    on_line(line.trim_end_matches('\r'));
                }
                self.buf.clear();
                self.skipping = false;
            } else if !self.skipping {
                if self.buf.len() >= self.max {
                    self.buf.clear();
                    self.skipping = true;
                } else {
                    self.buf.push(b);
                }
            }
        }
    }

    /// The last line when the output did not end with a line break.
    pub fn finish(&mut self, on_line: &mut dyn FnMut(&str)) {
        if !self.skipping && !self.buf.is_empty() {
            let line = String::from_utf8_lossy(&self.buf);
            on_line(line.trim_end_matches('\r'));
        }
        self.buf.clear();
        self.skipping = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_split_and_bounded() {
        let mut got: Vec<String> = Vec::new();
        let mut l = Lines::new(8);
        let mut take = |s: &str| got.push(s.to_string());
        l.push(b"eins\nzw", &mut take);
        l.push(b"ei\r\n", &mut take);
        l.push(b"viel zu lange zeile\nkurz\nrest", &mut take);
        l.finish(&mut take);
        assert_eq!(got, ["eins", "zwei", "kurz", "rest"]);
        let mut got: Vec<String> = Vec::new();
        let mut l = Lines::new(100);
        l.push(&[b'a', 0xff, b'\n'], &mut |s| got.push(s.to_string()));
        assert_eq!(got, ["a\u{fffd}"]);
    }

    #[test]
    fn the_child_environment_has_only_absolute_path_folders() {
        let env = child_env(&[("PATH".into(), "/opt/bin:.:rel/x::/usr/bin".into())]);
        if cfg!(unix) {
            assert_eq!(
                env[0],
                ("PATH".to_string(), "/opt/bin:/usr/bin".to_string())
            );
        }
        assert!(env.iter().any(|(k, v)| k == "PYTHONUTF8" && v == "1"));
        assert!(!env.iter().any(|(k, _)| k == "ANTHROPIC_API_KEY"));
    }

    #[test]
    fn a_cancelled_token_stops_before_anything_starts() {
        let c = Cancel::new();
        assert!(c.check().is_ok());
        let child = c.child();
        child.cancel();
        assert!(
            child.is_cancelled() && !c.is_cancelled(),
            "a step can end on its own"
        );
        let other = c.child();
        c.cancel();
        assert!(other.is_cancelled(), "and ends with its job");
        assert_eq!(c.check().unwrap_err().code, AppErrorCode::Cancelled);
        let r = run(
            &Run {
                program: Path::new("/nowhere"),
                args: &[],
                cwd: Path::new("/"),
                env: &[],
                stdin: None,
                timeout: None,
            },
            &c,
            &mut |_| {},
        );
        assert_eq!(r.unwrap_err().code, AppErrorCode::Cancelled);
    }

    #[cfg(unix)]
    mod unix {
        use super::super::*;
        use std::os::unix::fs::PermissionsExt;
        use tempfile::tempdir;

        fn script(dir: &Path, body: &str) -> std::path::PathBuf {
            let p = dir.join("prog");
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        }

        fn env() -> Vec<(String, String)> {
            vec![("PATH".into(), "/usr/bin:/bin".into())]
        }

        fn go(
            program: &Path,
            args: &[String],
            cwd: &Path,
            stdin: Option<&[u8]>,
            cancel: &Cancel,
        ) -> (Result<Finished, AppError>, String) {
            let mut out = Vec::new();
            let e = env();
            let r = run(
                &Run {
                    program,
                    args,
                    cwd,
                    env: &e,
                    stdin,
                    timeout: Some(Duration::from_secs(20)),
                },
                cancel,
                &mut |b| out.extend_from_slice(b),
            );
            (r, String::from_utf8_lossy(&out).into_owned())
        }

        #[test]
        fn output_arguments_working_folder_and_a_clean_environment() {
            let d = tempdir().unwrap();
            let work = d.path().join("ordner ü");
            std::fs::create_dir(&work).unwrap();
            let p = script(
                d.path(),
                "pwd\nfor a in \"$@\"; do echo \"[$a]\"; done\necho \"home=${HOME:-none} secret=${KN_SECRET:-none}\"\necho oops >&2",
            );
            // SAFETY: test-only; the variable must not reach the child
            unsafe { std::env::set_var("KN_SECRET", "x") };
            let args = vec![
                "--opt=a b".to_string(),
                "$(touch pwned)".to_string(),
                "--".to_string(),
                "; rm -rf".to_string(),
            ];
            let (r, out) = go(&p, &args, &work, None, &Cancel::new());
            let r = r.unwrap();
            assert!(r.success);
            assert_eq!(r.stderr, "oops\n");
            let lines: Vec<&str> = out.lines().collect();
            assert!(lines[0].ends_with("ordner ü"));
            assert_eq!(
                &lines[1..5],
                ["[--opt=a b]", "[$(touch pwned)]", "[--]", "[; rm -rf]"]
            );
            assert_eq!(lines[5], "home=none secret=none");
            assert!(!work.join("pwned").exists());
        }

        #[test]
        fn failure_stdin_and_a_missing_program() {
            let d = tempdir().unwrap();
            let p = script(d.path(), "cat\necho 'ERROR: kaputt' >&2\nexit 3");
            let (r, out) = go(
                &p,
                &[],
                d.path(),
                Some("über stdin\n".as_bytes()),
                &Cancel::new(),
            );
            let r = r.unwrap();
            assert!(!r.success);
            assert_eq!(out, "über stdin\n");
            assert_eq!(r.stderr, "ERROR: kaputt\n");
            let (r, _) = go(
                &d.path().join("nicht-da"),
                &[],
                d.path(),
                None,
                &Cancel::new(),
            );
            assert_eq!(r.unwrap_err().code, AppErrorCode::ToolMissing);
            // a lot of noise on stderr: only the end is kept
            let p = script(
                d.path(),
                "i=0; while [ $i -lt 3000 ]; do echo 'rauschen rauschen rauschen' >&2; i=$((i+1)); done; echo ENDE >&2",
            );
            let (r, _) = go(&p, &[], d.path(), None, &Cancel::new());
            let r = r.unwrap();
            assert!(r.stderr.len() <= STDERR_KEEP);
            assert!(r.stderr.ends_with("ENDE\n"));
        }

        fn alive(pid: i32) -> bool {
            // SAFETY: signal 0 only checks for existence.
            unsafe { libc::kill(pid, 0) == 0 }
        }

        #[test]
        fn cancelling_ends_the_program_and_what_it_started() {
            let d = tempdir().unwrap();
            let pid_file = d.path().join("pid");
            let p = script(
                d.path(),
                &format!(
                    "sleep 60 &\necho $! > '{}'\necho started\nwait",
                    pid_file.display()
                ),
            );
            let cancel = Cancel::new();
            let c2 = cancel.clone();
            let pf = pid_file.clone();
            let watcher = std::thread::spawn(move || {
                let until = Instant::now() + Duration::from_secs(10);
                while !pf.exists() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::sleep(Duration::from_millis(100));
                c2.cancel();
            });
            let start = Instant::now();
            let (r, out) = go(&p, &[], d.path(), None, &cancel);
            watcher.join().unwrap();
            assert_eq!(r.unwrap_err().code, AppErrorCode::Cancelled);
            assert!(out.contains("started"));
            assert!(start.elapsed() < Duration::from_secs(8));
            let pid: i32 = std::fs::read_to_string(&pid_file)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let until = Instant::now() + Duration::from_secs(5);
            while alive(pid) {
                assert!(Instant::now() < until, "the grandchild survived the cancel");
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        /// Review 001 #8: a descendant that left the group and keeps stderr open must not hold us.
        #[test]
        fn a_runaway_that_keeps_stderr_open_does_not_block_the_end() {
            let d = tempdir().unwrap();
            let p = script(
                d.path(),
                "/usr/bin/perl -e 'use POSIX; POSIX::setsid(); sleep 20' </dev/null >/dev/null &\necho fertig",
            );
            let start = Instant::now();
            let (r, out) = go(&p, &[], d.path(), None, &Cancel::new());
            assert!(r.unwrap().success);
            assert_eq!(out, "fertig\n");
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "waited for the runaway: {:?}",
                start.elapsed()
            );
        }

        #[test]
        fn a_program_that_ignores_the_request_is_killed_and_a_time_limit_ends_it() {
            let d = tempdir().unwrap();
            let p = script(
                d.path(),
                "trap '' TERM\necho ready\nwhile true; do sleep 1; done",
            );
            let e = env();
            let start = Instant::now();
            let r = run(
                &Run {
                    program: &p,
                    args: &[],
                    cwd: d.path(),
                    env: &e,
                    stdin: None,
                    timeout: Some(Duration::from_millis(300)),
                },
                &Cancel::new(),
                &mut |_| {},
            );
            assert_eq!(r.unwrap_err().code, AppErrorCode::Io);
            assert!(start.elapsed() < Duration::from_secs(6));
        }
    }
}
