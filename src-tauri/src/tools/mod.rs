//! Finding yt-dlp, ffmpeg, a JavaScript runtime and – optional – whisper.cpp (`whisper-cli`): the setting (an absolute path) → the
//! folders of the start `PATH` (the usual places + the app's own `PATH`, [`env`]). Nothing is
//! downloaded, installed or updated. The status runs `--version` with a time limit; what the
//! program prints is cut to a version.
//!
//! Taken from Files and Folders (`url_download/tools.rs`, design 078 E-a and review #3/#5c);
//! new here: the report names the folders that were searched.

pub mod env;

use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// A PyInstaller binary unpacks itself on its first start.
pub const YT_DLP_TIMEOUT: Duration = Duration::from_secs(20);
pub const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
/// A yt-dlp older than this gets a hint (sites change, old versions break).
pub const OUTDATED_DAYS: i64 = 90;
pub const MIN_DENO: [u32; 3] = [2, 3, 0];
pub const MIN_NODE: [u32; 3] = [22, 0, 0];
const MAX_VERSION_OUTPUT: u64 = 4096;

/// The settings `tools.*Path` (design 001, 002); empty = search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolSettings {
    pub yt_dlp: String,
    pub ffmpeg: String,
    pub js_runtime: String,
    pub whisper: String,
}

#[cfg(unix)]
pub(crate) fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
pub(crate) fn is_program(p: &Path) -> bool {
    p.is_file()
}

/// `name` in the first of `dirs` that has it (Windows: `name.exe`).
pub fn find_in(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    dirs.iter()
        .filter(|d| d.is_absolute())
        .map(|d| d.join(&file))
        .find(|p| is_program(p))
}

/// The folders of `PATH` in `env` (the start environment), else of the app's own `PATH`.
pub fn path_dirs(env: &[(String, String)]) -> Vec<PathBuf> {
    let path = env
        .iter()
        .find(|(k, _)| k == "PATH")
        .map(|(_, v)| std::ffi::OsString::from(v))
        .or_else(|| std::env::var_os("PATH"))
        .unwrap_or_default();
    std::env::split_paths(&path).collect()
}

/// One program: where it is, and whether the user named the place.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub path: Option<PathBuf>,
    /// The setting names a path (found or not) – nothing was searched.
    pub configured: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Located {
    pub yt_dlp: Found,
    pub ffmpeg: Found,
    pub js_runtime: Found,
    /// `deno` | `node`
    pub js_name: Option<String>,
    /// `whisper-cli` of whisper.cpp – optional.
    pub whisper: Found,
}

/// Whether a configured path may be run at all (review 078 #3). Windows: no UNC path
/// (`\\server\share\…`, also written with `/`) and no device or verbatim path – a setting must
/// not start a program from another machine.
pub fn local_path(path: &str, windows: bool) -> bool {
    !(windows && (path.starts_with("\\\\") || path.starts_with("//")))
}

fn configured(setting: &str) -> Option<Found> {
    if setting.is_empty() {
        return None;
    }
    let p = PathBuf::from(setting);
    Some(Found {
        path: (p.is_absolute() && local_path(setting, cfg!(windows)) && is_program(&p))
            .then_some(p),
        configured: true,
    })
}

fn search(dirs: &[PathBuf], name: &str) -> Found {
    Found {
        path: find_in(dirs, name),
        configured: false,
    }
}

/// `deno` unless the file is called like node.
fn runtime_name(p: &Path) -> String {
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if stem.starts_with("node") {
        "node".into()
    } else {
        "deno".into()
    }
}

pub fn locate(settings: &ToolSettings, dirs: &[PathBuf]) -> Located {
    let yt_dlp = configured(&settings.yt_dlp).unwrap_or_else(|| search(dirs, "yt-dlp"));
    let ffmpeg = configured(&settings.ffmpeg).unwrap_or_else(|| search(dirs, "ffmpeg"));
    let (js_runtime, js_name) = match configured(&settings.js_runtime) {
        Some(f) => {
            let name = f.path.as_deref().map(runtime_name);
            (f, name)
        }
        None => {
            let deno = search(dirs, "deno");
            if deno.path.is_some() {
                (deno, Some("deno".to_string()))
            } else {
                let node = search(dirs, "node");
                let name = node.path.is_some().then(|| "node".to_string());
                (node, name)
            }
        }
    };
    // only whisper.cpp: the Python program `whisper` loads missing models from the network
    let whisper = configured(&settings.whisper).unwrap_or_else(|| search(dirs, "whisper-cli"));
    Located {
        yt_dlp,
        ffmpeg,
        js_runtime,
        js_name,
        whisper,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolState {
    Ok,
    #[default]
    Missing,
    /// Found, but below the version yt-dlp needs (JavaScript runtime).
    TooOld,
    /// Found, but it did not start or did not answer `--version` in time.
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub state: ToolState,
    pub version: Option<String>,
    pub path: Option<String>,
    /// JavaScript runtime: `deno` | `node`.
    pub name: Option<String>,
    /// The path comes from the settings.
    pub configured: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsReport {
    pub yt_dlp: ToolStatus,
    pub ffmpeg: ToolStatus,
    pub js_runtime: ToolStatus,
    /// The local speech recogniser – optional, nothing waits for it.
    pub whisper: ToolStatus,
    /// The version date of yt-dlp is older than [`OUTDATED_DAYS`].
    pub yt_dlp_outdated: bool,
    /// The folders that were searched, in order (for "what is missing and where we looked").
    pub searched: Vec<String>,
}

/// The first line a program prints for its version argument, `None` when it does not
/// start, fails or takes longer than `timeout` (then it is killed).
pub fn run_version(
    program: &Path,
    arg: &str,
    env: &[(String, String)],
    timeout: Duration,
) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.arg(arg);
    for (k, v) in env {
        cmd.env(k, v);
    }
    // its own process group: a check that hangs is ended with everything it started
    // (review 078 #5c)
    #[cfg(unix)]
    let spawned = crate::platform::process::spawn_group_quiet(cmd);
    #[cfg(not(unix))]
    let spawned = crate::platform::process::spawn_group(cmd);
    let mut g = spawned.ok()?;
    drop(g.child.stderr.take());
    let stdout = g.child.stdout.take()?;
    // the reader hands its bytes over a channel: a grandchild that keeps the pipe open
    // must not make us wait beyond the time limit
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("kn-tool-version".into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout.take(MAX_VERSION_OUTPUT).read_to_end(&mut bytes);
            let _ = tx.send(bytes);
        })
        .ok()?;
    let deadline = Instant::now() + timeout;
    let status = loop {
        match g.child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => break None,
        }
    };
    // whatever is left of the group ends now – after a time-out and after an answer
    g.kill();
    let Some(status) = status else {
        let _ = g.child.wait();
        return None;
    };
    if !status.success() {
        return None;
    }
    let bytes = rx.recv_timeout(Duration::from_secs(1)).ok()?;
    String::from_utf8_lossy(&bytes)
        .lines()
        .next()
        .map(str::to_string)
}

/// The version in a first line: `2026.11.23`, `ffmpeg version 9.1 Copyright …`,
/// `deno 2.9.8 (stable, …)`, `v24.21.0`. Cut to harmless characters.
pub fn parse_version(line: &str) -> Option<String> {
    let word = line.split_whitespace().find(|w| {
        w.trim_start_matches(['v', 'n', 'N'])
            .starts_with(|c: char| c.is_ascii_digit())
    })?;
    let v: String = word
        .trim_start_matches('v')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '_' | '-'))
        .take(40)
        .collect();
    (!v.is_empty()).then_some(v)
}

/// The leading numbers of a version (`2.9.8` → `[2, 9, 8]`, `n7.1-12-g…` → `[7, 1]`).
pub fn version_numbers(v: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in v
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .split('.')
        .take(4)
    {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        let Ok(n) = digits.parse() else {
            break;
        };
        out.push(n);
        if digits.len() != part.len() {
            break;
        }
    }
    out
}

fn at_least(v: &str, min: [u32; 3]) -> bool {
    let mut n = version_numbers(v);
    n.resize(3, 0);
    n[..3] >= min[..]
}

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn today_days() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

/// yt-dlp's version is its release date (`2026.11.23`, nightly `2026.11.23.232815`).
pub fn outdated(version: &str, today: i64) -> bool {
    let n = version_numbers(version);
    let [y, m, d, ..] = n.as_slice() else {
        return false;
    };
    if !(2000..=9999).contains(y) || !(1..=12).contains(m) || !(1..=31).contains(d) {
        return false;
    }
    today - days_from_civil(i64::from(*y), i64::from(*m), i64::from(*d)) > OUTDATED_DAYS
}

/// The version in what `whisper-cli --version` prints (`whisper.cpp version: 1.9.6`). Any
/// other first line is not whisper.cpp – or a build too old to know the option.
pub fn whisper_version(line: &str) -> Option<String> {
    line.strip_prefix(crate::transcript::whisper::VERSION_PREFIX)
        .and_then(parse_version)
}

fn status(
    found: &Found,
    name: Option<&str>,
    arg: &str,
    env: &[(String, String)],
    timeout: Duration,
    min: Option<[u32; 3]>,
) -> ToolStatus {
    status_with(found, name, arg, env, timeout, min, parse_version)
}

fn status_with(
    found: &Found,
    name: Option<&str>,
    arg: &str,
    env: &[(String, String)],
    timeout: Duration,
    min: Option<[u32; 3]>,
    version_of: fn(&str) -> Option<String>,
) -> ToolStatus {
    let Some(path) = &found.path else {
        return ToolStatus {
            configured: found.configured,
            name: name.map(str::to_string),
            ..ToolStatus::default()
        };
    };
    let version = run_version(path, arg, env, timeout)
        .as_deref()
        .and_then(version_of);
    let state = match (&version, min) {
        (None, _) => ToolState::Failed,
        (Some(v), Some(min)) if !at_least(v, min) => ToolState::TooOld,
        _ => ToolState::Ok,
    };
    ToolStatus {
        state,
        version,
        path: Some(path.to_string_lossy().into_owned()),
        name: name.map(str::to_string),
        configured: found.configured,
    }
}

/// Runs the version checks (blocks; a few hundred milliseconds, at worst the time limits).
pub fn probe(located: &Located, env: &[(String, String)], today: i64) -> ToolsReport {
    let yt_dlp = status(
        &located.yt_dlp,
        None,
        "--version",
        env,
        YT_DLP_TIMEOUT,
        None,
    );
    let ffmpeg = status(
        &located.ffmpeg,
        None,
        "-version",
        env,
        VERSION_TIMEOUT,
        None,
    );
    let js_name = located.js_name.as_deref();
    let js_runtime = status(
        &located.js_runtime,
        js_name,
        "--version",
        env,
        VERSION_TIMEOUT,
        Some(if js_name == Some("node") {
            MIN_NODE
        } else {
            MIN_DENO
        }),
    );
    let whisper = status_with(
        &located.whisper,
        None,
        "--version",
        env,
        VERSION_TIMEOUT,
        None,
        whisper_version,
    );
    let yt_dlp_outdated = yt_dlp
        .version
        .as_deref()
        .is_some_and(|v| outdated(v, today));
    ToolsReport {
        yt_dlp,
        ffmpeg,
        js_runtime,
        whisper,
        yt_dlp_outdated,
        searched: Vec::new(),
    }
}

/// [`locate`] + [`probe`] over `dirs`, with the folders named in the report.
pub fn report(
    settings: &ToolSettings,
    dirs: &[PathBuf],
    env: &[(String, String)],
    today: i64,
) -> ToolsReport {
    let mut r = probe(&locate(settings, dirs), env, today);
    r.searched = dirs
        .iter()
        .filter(|d| d.is_absolute())
        .map(|d| d.to_string_lossy().into_owned())
        .collect();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_cut_to_versions() {
        for (line, want) in [
            ("2026.11.23", Some("2026.11.23")),
            ("2026.11.23.232815", Some("2026.11.23.232815")),
            (
                "ffmpeg version 9.1 Copyright (c) 2000-2026 the FFmpeg developers",
                Some("9.1"),
            ),
            (
                "ffmpeg version n7.1-12-gabc Copyright",
                Some("n7.1-12-gabc"),
            ),
            (
                "deno 2.9.8 (stable, release, aarch64-apple-darwin)",
                Some("2.9.8"),
            ),
            ("v24.21.0", Some("24.21.0")),
            ("2026.11.23<script>alert(1)</script>", Some("2026.11.23")),
            ("no version here", None),
            ("", None),
        ] {
            assert_eq!(parse_version(line).as_deref(), want, "{line:?}");
        }
        let long = format!("1.{}", "2".repeat(500));
        assert_eq!(parse_version(&long).unwrap().len(), 40);
        assert_eq!(version_numbers("2.9.8"), [2, 9, 8]);
        assert_eq!(version_numbers("n7.1-12-gabc"), [7, 1]);
        assert_eq!(version_numbers("24.21.0"), [24, 21, 0]);
        assert_eq!(version_numbers("x"), Vec::<u32>::new());
        assert!(at_least("2.3.0", MIN_DENO));
        assert!(at_least("2.9.8", MIN_DENO));
        assert!(at_least("3", MIN_DENO));
        assert!(!at_least("2.2.12", MIN_DENO));
        assert!(!at_least("1.46.3", MIN_DENO));
        assert!(at_least("22.0.0", MIN_NODE));
        assert!(!at_least("20.18.1", MIN_NODE));
    }

    #[test]
    fn an_old_yt_dlp_is_outdated() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2026, 11, 25), 20_782);
        let today = days_from_civil(2026, 11, 25);
        assert!(!outdated("2026.11.23", today));
        assert!(!outdated("2026.08.27", today), "90 days");
        assert!(outdated("2026.08.26", today), "91 days");
        assert!(outdated("2025.01.15.232815", today));
        // not a date: no hint
        assert!(!outdated("9.1", today));
        assert!(!outdated("0.0.0", today));
        assert!(!outdated("", today));
    }

    /// Review 078 #3: a path from the settings never names a program on another machine.
    #[test]
    fn network_and_device_paths_are_no_programs() {
        for (p, windows, ok) in [
            ("C:\\Tools\\yt-dlp.exe", true, true),
            ("\\\\server\\share\\yt-dlp.exe", true, false),
            ("//server/share/yt-dlp.exe", true, false),
            ("\\\\?\\C:\\Tools\\yt-dlp.exe", true, false),
            ("\\\\.\\pipe\\x", true, false),
            ("/opt/homebrew/bin/yt-dlp", false, true),
            ("//opt/yt-dlp", false, true),
        ] {
            assert_eq!(local_path(p, windows), ok, "{p}");
        }
    }

    /// What this machine has – not part of `pnpm check` (depends on what is installed):
    /// `cargo test probe_this_machine -- --ignored --nocapture`. Run it with a minimal `PATH`
    /// (`env -i HOME="$HOME" PATH=/usr/bin:/bin …`) to see what an app started from the Finder
    /// finds.
    #[test]
    #[ignore = "depends on the programs installed on this machine"]
    fn probe_this_machine() {
        let env = env::tool_env();
        let r = report(
            &ToolSettings::default(),
            &path_dirs(&env),
            &env,
            today_days(),
        );
        println!("{}", serde_json::to_string_pretty(&r).unwrap());
        assert_eq!(r.yt_dlp.state, ToolState::Ok);
        assert_eq!(r.ffmpeg.state, ToolState::Ok);
    }

    #[cfg(unix)]
    mod unix {
        use super::super::*;
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        use tempfile::tempdir;

        fn program(dir: &Path, name: &str, script: &str) -> PathBuf {
            let p = dir.join(name);
            fs::write(&p, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
            p
        }

        #[test]
        fn programs_are_found_in_the_path_folders_in_order() {
            let d = tempdir().unwrap();
            let (a, b, c) = (d.path().join("a"), d.path().join("b ü"), d.path().join("c"));
            for x in [&a, &b, &c] {
                fs::create_dir(x).unwrap();
            }
            program(&b, "yt-dlp", "echo 2026.11.23");
            program(&c, "yt-dlp", "echo 2020.01.01");
            program(&c, "node", "echo v24.0.0");
            // not executable, a folder, a relative entry: skipped
            fs::write(a.join("yt-dlp"), "x").unwrap();
            fs::create_dir(a.join("ffmpeg")).unwrap();
            let dirs = vec![PathBuf::from("rel"), a.clone(), b.clone(), c.clone()];
            let l = locate(&ToolSettings::default(), &dirs);
            assert_eq!(l.yt_dlp.path, Some(b.join("yt-dlp")));
            assert!(!l.yt_dlp.configured);
            assert_eq!(l.ffmpeg.path, None);
            // no deno: node
            assert_eq!(l.js_runtime.path, Some(c.join("node")));
            assert_eq!(l.js_name.as_deref(), Some("node"));
            program(&a, "deno", "echo deno 2.9.8");
            let l = locate(&ToolSettings::default(), &dirs);
            assert_eq!(l.js_name.as_deref(), Some("deno"));
            assert_eq!(
                path_dirs(&[("PATH".into(), format!("{}:{}", a.display(), b.display()))]),
                [a, b]
            );
        }

        #[test]
        fn a_setting_wins_and_is_not_searched_around() {
            let d = tempdir().unwrap();
            let bin = d.path().join("bin");
            fs::create_dir(&bin).unwrap();
            program(&bin, "yt-dlp", "echo 2026.11.23");
            let own = program(d.path(), "my-ytdlp", "echo 2026.01.01");
            let node = program(d.path(), "nodejs", "echo v22.1.0");
            let dirs = vec![bin.clone()];
            let l = locate(
                &ToolSettings {
                    yt_dlp: own.to_string_lossy().into_owned(),
                    ffmpeg: "/nowhere/ffmpeg".into(),
                    js_runtime: node.to_string_lossy().into_owned(),
                    whisper: String::new(),
                },
                &dirs,
            );
            assert_eq!(l.yt_dlp.path, Some(own));
            assert!(l.yt_dlp.configured);
            // a wrong setting is "missing", not silently replaced
            assert_eq!(l.ffmpeg.path, None);
            assert!(l.ffmpeg.configured);
            assert_eq!(l.js_name.as_deref(), Some("node"));
            // a relative setting is never run
            let l = locate(
                &ToolSettings {
                    yt_dlp: "yt-dlp".into(),
                    ..ToolSettings::default()
                },
                &dirs,
            );
            assert_eq!(l.yt_dlp.path, None);
        }

        #[test]
        fn the_status_runs_the_version_checks() {
            let d = tempdir().unwrap();
            let dir = d.path().to_path_buf();
            program(&dir, "yt-dlp", "echo 2020.01.01");
            program(
                &dir,
                "ffmpeg",
                "[ \"$1\" = -version ] && echo 'ffmpeg version 9.1 Copyright'",
            );
            program(&dir, "deno", "echo 'deno 1.46.3 (release)'");
            let l = locate(&ToolSettings::default(), std::slice::from_ref(&dir));
            let t = probe(&l, &[], days_from_civil(2026, 11, 25));
            assert_eq!(t.yt_dlp.state, ToolState::Ok);
            assert_eq!(t.yt_dlp.version.as_deref(), Some("2020.01.01"));
            assert!(t.yt_dlp_outdated);
            assert_eq!(t.ffmpeg.state, ToolState::Ok);
            assert_eq!(t.ffmpeg.version.as_deref(), Some("9.1"));
            assert_eq!(t.js_runtime.state, ToolState::TooOld);
            assert_eq!(t.js_runtime.name.as_deref(), Some("deno"));
            // nothing there
            let t = probe(&Located::default(), &[], 0);
            assert_eq!(t.yt_dlp.state, ToolState::Missing);
            assert_eq!(t.ffmpeg.state, ToolState::Missing);
            assert!(!t.yt_dlp_outdated);
            let json = serde_json::to_value(&t).unwrap();
            assert_eq!(json["ytDlp"]["state"], "missing");
            assert_eq!(json["jsRuntime"]["state"], "missing");
            assert_eq!(json["ytDlpOutdated"], false);
            assert_eq!(json["searched"], serde_json::json!([]));
        }

        #[test]
        fn whisper_cpp_is_optional_and_must_say_who_it_is() {
            let d = tempdir().unwrap();
            let dir = d.path().to_path_buf();
            // not there: nothing is wrong with the rest
            let l = locate(&ToolSettings::default(), std::slice::from_ref(&dir));
            assert_eq!(l.whisper, Found::default());
            assert_eq!(probe(&l, &[], 0).whisper.state, ToolState::Missing);
            // the Python program of the same family is not looked for
            program(&dir, "whisper", "echo 20250625");
            assert_eq!(
                locate(&ToolSettings::default(), std::slice::from_ref(&dir))
                    .whisper
                    .path,
                None
            );
            program(
                &dir,
                "whisper-cli",
                "[ \"$1\" = --version ] && echo 'whisper.cpp version: 1.9.6'",
            );
            let l = locate(&ToolSettings::default(), std::slice::from_ref(&dir));
            let t = probe(&l, &[], 0);
            assert_eq!(t.whisper.state, ToolState::Ok);
            assert_eq!(t.whisper.version.as_deref(), Some("1.9.6"));
            assert_eq!(
                serde_json::to_value(&t).unwrap()["whisper"]["version"],
                "1.9.6"
            );
            // an old build answers an unknown option with exit code 0 and nothing on stdout;
            // another program answers with something else: neither is used
            for script in [
                "exit 0",
                "echo 'usage: whisper-cli [options]'",
                "echo 1.9.6",
            ] {
                let own = program(&dir, "eigenes", script);
                let l = locate(
                    &ToolSettings {
                        whisper: own.to_string_lossy().into_owned(),
                        ..ToolSettings::default()
                    },
                    std::slice::from_ref(&dir),
                );
                assert!(l.whisper.configured);
                assert_eq!(
                    probe(&l, &[], 0).whisper.state,
                    ToolState::Failed,
                    "{script}"
                );
            }
            assert_eq!(
                whisper_version("whisper.cpp version: 1.9.6-dev").as_deref(),
                Some("1.9.6-dev")
            );
            assert_eq!(whisper_version("version: 1.9.6"), None);
        }

        #[test]
        fn the_report_names_the_folders_that_were_searched() {
            let d = tempdir().unwrap();
            let (a, b) = (d.path().join("a"), d.path().join("b ü"));
            for x in [&a, &b] {
                fs::create_dir(x).unwrap();
            }
            program(&b, "ffmpeg", "echo 'ffmpeg version 9.1 Copyright'");
            let dirs = vec![PathBuf::from("rel"), a.clone(), b.clone()];
            let r = report(&ToolSettings::default(), &dirs, &[], 0);
            assert_eq!(r.yt_dlp.state, ToolState::Missing);
            assert_eq!(r.ffmpeg.state, ToolState::Ok);
            // relative entries are never searched, so they are not named either
            assert_eq!(
                r.searched,
                [
                    a.to_string_lossy().into_owned(),
                    b.to_string_lossy().into_owned()
                ]
            );
        }

        /// Review 078 #5c: a version check that hangs is ended with everything it started.
        #[test]
        fn a_hanging_version_check_ends_with_its_children() {
            let d = tempdir().unwrap();
            let pid_file = d.path().join("pid");
            let hang = program(
                d.path(),
                "hang",
                &format!("sleep 30 &\necho $! > '{}'\nwait", pid_file.display()),
            );
            assert_eq!(
                run_version(&hang, "--version", &[], Duration::from_millis(400)),
                None
            );
            let pid: i32 = fs::read_to_string(&pid_file)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            // SAFETY: signal 0 only checks for existence.
            while unsafe { libc::kill(pid, 0) } == 0 {
                assert!(
                    Instant::now() < deadline,
                    "the child of the version check survived"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
        }

        #[test]
        fn a_program_that_fails_or_hangs_is_reported() {
            let d = tempdir().unwrap();
            let bad = program(d.path(), "bad", "exit 3");
            let silent = program(d.path(), "silent", "exit 0");
            let slow = program(d.path(), "slow", "sleep 30");
            let t = Duration::from_secs(5);
            assert_eq!(run_version(&bad, "--version", &[], t), None);
            assert_eq!(run_version(&silent, "--version", &[], t), None);
            assert_eq!(
                run_version(Path::new("/nowhere/x"), "--version", &[], t),
                None
            );
            let start = Instant::now();
            assert_eq!(
                run_version(&slow, "--version", &[], Duration::from_millis(200)),
                None
            );
            assert!(start.elapsed() < Duration::from_secs(5));
            let f = Found {
                path: Some(bad),
                configured: true,
            };
            let s = status(&f, None, "--version", &[], t, None);
            assert_eq!(s.state, ToolState::Failed);
            assert!(s.configured);
        }
    }
}
