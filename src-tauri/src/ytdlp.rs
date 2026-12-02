//! yt-dlp without a shell: the argument arrays and the lines we read back. Only this module
//! builds arguments – every value is one element `--opt=value` (a value can never be read
//! as an option), exactly one checked URL follows `--`, and no helper is looked up by its
//! bare name (`--ffmpeg-location`, `--no-js-runtimes` plus the runtime that was found).
//!
//! What yt-dlp prints is hostile (titles and error texts come from the network): only
//! lines that start with the random marker of the process count, numbers are read as
//! numbers, texts as JSON strings that are cleaned and bounded. Nothing of it is logged.
//! The pattern is taken from Files and Folders (`url_download/args.rs`, `progress.rs`).

use crate::text::clean_line;
use crate::transcript::SourceKind;
use crate::transcript::track::{self, Track};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_LINE: usize = 16 * 1024;
pub const MAX_TITLE: usize = 300;
pub const MAX_ERROR: usize = 300;

/// Browsers yt-dlp can read cookies from (`--cookies-from-browser`) – the name only, no
/// profile, no keyring, no container. Taken over from Files and Folders
/// (`src-tauri/src/url_download/mod.rs`, same author, MIT). Keep in sync with
/// `COOKIE_BROWSERS` in `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Browser {
    Brave,
    Chrome,
    Chromium,
    Edge,
    Firefox,
    Opera,
    Safari,
    Vivaldi,
}

impl Browser {
    pub fn arg(self) -> &'static str {
        match self {
            Browser::Brave => "brave",
            Browser::Chrome => "chrome",
            Browser::Chromium => "chromium",
            Browser::Edge => "edge",
            Browser::Firefox => "firefox",
            Browser::Opera => "opera",
            Browser::Safari => "safari",
            Browser::Vivaldi => "vivaldi",
        }
    }
}

/// Whether yt-dlp's error line asks for a sign-in: every such error names yt-dlp's own
/// cookie options ("Use --cookies-from-browser or --cookies for the authentication"),
/// YouTube's bot check among them. Only the error code depends on it – the line stays
/// foreign text. Taken over from Files and Folders (`url_download/progress.rs`).
pub fn asks_for_sign_in(error: &str) -> bool {
    error.contains("--cookies-from-browser") || error.contains("Sign in to confirm")
}

/// Whether yt-dlp's error line says that it found no cookie store of the browser: the
/// browser is not installed – or the system does not let this app read the data of other
/// apps (macOS without Full Disk Access; measured 2026-12-02, yt-dlp 2026.11.23). The line
/// stays foreign text; only the error code depends on it.
pub fn cookies_unreadable(error: &str) -> bool {
    error.contains("cookies database")
}

/// The programs a run uses – found by Rust, never named by the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programs {
    /// Empty when yt-dlp is missing and no row of the job needs it (files only).
    pub yt_dlp: PathBuf,
    pub ffmpeg: PathBuf,
    /// Next to ffmpeg; only needed for video files of this machine.
    pub ffprobe: Option<PathBuf>,
    /// `deno` | `node` and its path.
    pub js_runtime: Option<(String, PathBuf)>,
    /// The one thing here that is the user's choice for this job – one of eight names,
    /// never a path. `None`: yt-dlp reads no cookies.
    pub cookies_browser: Option<Browser>,
}

fn common(p: &Programs) -> Vec<String> {
    let mut a: Vec<String> = [
        "--ignore-config",
        "--no-exec",
        "--no-playlist",
        // a URL that is only a playlist or a channel: its first video, nothing else
        "--playlist-items=1",
        // a live stream would record until somebody cancels
        "--match-filters=!is_live",
        "--color=never",
        "--encoding=utf-8",
        "--no-js-runtimes",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some((name, path)) = &p.js_runtime
        && matches!(name.as_str(), "deno" | "node")
    {
        a.push(format!("--js-runtimes={name}:{}", path.display()));
    }
    a.push(format!("--ffmpeg-location={}", p.ffmpeg.display()));
    if let Some(b) = p.cookies_browser {
        a.push(format!("--cookies-from-browser={}", b.arg()));
    }
    a
}

fn finish(mut a: Vec<String>, url: &str) -> Vec<String> {
    a.push("--".into());
    a.push(url.to_string());
    a
}

/// What is known about the video and which subtitle tracks exist – no download.
pub fn probe_args(p: &Programs, marker: &str, url: &str) -> Vec<String> {
    let mut a = common(p);
    a.extend(["--skip-download", "--quiet", "--no-warnings"].map(String::from));
    for (key, field) in [
        ("id", "%(id)j"),
        ("title", "%(title)j"),
        ("channel", "%(channel)j"),
        ("duration", "%(duration)j"),
        ("language", "%(language)j"),
        ("width", "%(width)j"),
        ("height", "%(height)j"),
        ("fps", "%(fps)j"),
        // a dictionary formatted as a list gives its keys
        ("subs", "%(subtitles|)l"),
        ("auto", "%(automatic_captions|)l"),
    ] {
        a.push(format!("--print={marker}|{key}|{field}"));
    }
    finish(a, url)
}

/// The video as `video.<ext>` into the working folder, at most `max_height` high.
pub fn download_args(p: &Programs, marker: &str, max_height: u32, url: &str) -> Vec<String> {
    let mut a = common(p);
    a.extend(
        [
            "--no-simulate",
            "--newline",
            "--progress",
            "--progress-delta=0.25",
        ]
        .map(String::from),
    );
    a.push(format!(
        "--progress-template=download:{marker}|dl|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s"
    ));
    a.push(format!(
        "--progress-template=postprocess:{marker}|pp|%(progress.status)s"
    ));
    a.push(format!("--print=after_move:{marker}|file|%(filepath)j"));
    a.push(format!("--format-sort=res:{max_height}"));
    a.push("--output=video.%(ext)s".into());
    finish(a, url)
}

/// One subtitle track as `subtitles.<track>.vtt` into the working folder. `None` when the
/// track name is not one we pass on.
pub fn subtitle_args(p: &Programs, track: &Track, url: &str) -> Option<Vec<String>> {
    if !track::valid_name(&track.name) {
        return None;
    }
    let mut a = common(p);
    a.extend(["--skip-download", "--quiet", "--no-warnings"].map(String::from));
    a.push(
        match track.kind {
            SourceKind::YoutubeManual => "--write-subs",
            SourceKind::YoutubeAuto => "--write-auto-subs",
            // not a track of YouTube
            SourceKind::Whisper => return None,
        }
        .into(),
    );
    a.push(format!("--sub-langs={}", track.name));
    a.push("--sub-format=vtt".into());
    a.push("--output=subtitles.%(ext)s".into());
    Some(finish(a, url))
}

/// The file yt-dlp writes for a track.
pub fn subtitle_file(track_name: &str) -> Option<String> {
    track::valid_name(track_name).then(|| format!("subtitles.{track_name}.vtt"))
}

/// A line of our protocol.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Id(String),
    Title(String),
    Channel(String),
    Duration(f64),
    Language(Option<String>),
    Width(u32),
    Height(u32),
    Fps(f64),
    /// Uploaded subtitle tracks.
    Subs(Vec<String>),
    /// Recognised and translated tracks.
    Auto(Vec<String>),
    Download {
        done: u64,
        /// 0 = unknown.
        total: u64,
        /// Bytes per second, 0 = unknown.
        rate: u64,
    },
    /// ffmpeg works on the files (merging, converting).
    Post,
    /// The finished file as yt-dlp names it.
    File(String),
}

fn number(s: &str) -> Option<f64> {
    let v: f64 = s.trim().parse().ok()?;
    (v.is_finite() && v >= 0.0).then_some(v)
}

fn json_text(s: &str, max: usize) -> Option<String> {
    match serde_json::from_str::<serde_json::Value>(s.trim()).ok()? {
        serde_json::Value::String(t) => Some(clean_line(&t, max)),
        _ => None,
    }
}

fn json_number(s: &str) -> Option<f64> {
    serde_json::from_str::<serde_json::Value>(s.trim())
        .ok()?
        .as_f64()
        .filter(|v| v.is_finite() && *v >= 0.0)
}

/// A video id as a harmless word.
fn id_text(s: &str) -> Option<String> {
    let t = json_text(s, 64)?;
    (!t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
    .then_some(t)
}

/// Reads one line of output. `None` for everything that is not a line of ours.
pub fn parse_line(marker: &str, line: &str) -> Option<Line> {
    if line.len() > MAX_LINE {
        return None;
    }
    let rest = line
        .trim_end_matches(['\r', '\n'])
        .strip_prefix(marker)?
        .strip_prefix('|')?;
    let (key, value) = rest.split_once('|')?;
    Some(match key {
        "id" => Line::Id(id_text(value)?),
        "title" => Line::Title(json_text(value, MAX_TITLE)?),
        "channel" => Line::Channel(json_text(value, MAX_TITLE)?),
        "duration" => Line::Duration(json_number(value)?.min(1_000_000.0)),
        "language" => Line::Language(json_text(value, 40).filter(|l| track::valid_name(l))),
        "width" => Line::Width(json_number(value)?.min(100_000.0) as u32),
        "height" => Line::Height(json_number(value)?.min(100_000.0) as u32),
        "fps" => Line::Fps(json_number(value)?.min(1000.0)),
        "subs" => Line::Subs(track::parse_list(value)),
        "auto" => Line::Auto(track::parse_list(value)),
        "dl" => {
            let mut parts = value.split('|');
            let done = number(parts.next()?)? as u64;
            let total = number(parts.next()?).unwrap_or(0.0);
            let estimate = number(parts.next()?).unwrap_or(0.0);
            let rate = number(parts.next()?).unwrap_or(0.0) as u64;
            Line::Download {
                done,
                total: if total > 0.0 { total } else { estimate } as u64,
                rate,
            }
        }
        "pp" => Line::Post,
        "file" => match serde_json::from_str::<serde_json::Value>(value.trim()).ok()? {
            serde_json::Value::String(p) if !p.is_empty() && p.len() <= 4096 => Line::File(p),
            _ => return None,
        },
        _ => return None,
    })
}

/// The last line of stderr that says what went wrong, cleaned and bounded – the technical
/// part of an error message, shown only when the user opens the details.
pub fn error_text(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let line = lines
        .iter()
        .rev()
        .find(|l| l.starts_with("ERROR:"))
        .or(lines.last())
        .copied()
        .unwrap_or("");
    clean_line(line, MAX_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://www.youtube.com/watch?v=nxG2eBmGImE";
    const M: &str = "KN0123456789abcdef0123456789abcdef";

    fn programs() -> Programs {
        Programs {
            yt_dlp: "/opt/homebrew/bin/yt-dlp".into(),
            ffmpeg: "/opt/homebrew/bin/ffmpeg".into(),
            ffprobe: None,
            js_runtime: Some(("deno".into(), "/opt/homebrew/bin/deno".into())),
            cookies_browser: None,
        }
    }

    #[test]
    fn cookies_are_read_only_from_a_browser_the_user_named() {
        let cookie = |a: &[String]| -> Vec<String> {
            a.iter()
                .filter(|x| x.contains("cookies"))
                .cloned()
                .collect()
        };
        // not asked for: no cookie option at all
        let p = programs();
        assert!(cookie(&probe_args(&p, M, URL)).is_empty());
        assert!(cookie(&download_args(&p, M, 720, URL)).is_empty());
        // asked for: every call to the network carries it, as one `--opt=value` before `--`
        let p = Programs {
            cookies_browser: Some(Browser::Chrome),
            ..programs()
        };
        let track = Track {
            name: "en".into(),
            kind: SourceKind::YoutubeAuto,
        };
        for a in [
            probe_args(&p, M, URL),
            download_args(&p, M, 720, URL),
            subtitle_args(&p, &track, URL).unwrap(),
        ] {
            well_formed(&a);
            assert_eq!(cookie(&a), ["--cookies-from-browser=chrome"]);
        }
        // the window names a browser, nothing more: no profile, no keyring, no file
        assert_eq!(
            serde_json::from_str::<Browser>(r#""firefox""#).unwrap(),
            Browser::Firefox
        );
        for bad in [
            r#""chrome:Profile 1""#,
            r#""Chrome""#,
            r#""/tmp/cookies.txt""#,
            r#""""#,
        ] {
            assert!(serde_json::from_str::<Browser>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cookie_store_that_cannot_be_read_is_recognised() {
        // measured 2026-12-02 (yt-dlp 2026.11.23, macOS 27.2): the system did not let the
        // app read the folder of the browser
        assert!(cookies_unreadable(
            "ERROR: could not find chrome cookies database in \
             \"/Users/x/Library/Application Support/Google/Chrome\""
        ));
        assert!(cookies_unreadable(
            "ERROR: could not find firefox cookies database in /Users/x/Library/Firefox"
        ));
        assert!(cookies_unreadable(
            "ERROR: could not find safari cookies database"
        ));
        assert!(!cookies_unreadable(
            "ERROR: [youtube] abc: Sign in to confirm you’re not a bot. Use \
             --cookies-from-browser or --cookies for the authentication."
        ));
        assert!(!cookies_unreadable(
            "ERROR: [youtube] abc123: Video unavailable"
        ));
    }

    #[test]
    fn a_line_that_asks_for_a_sign_in_is_recognised() {
        assert!(asks_for_sign_in(
            "ERROR: [youtube] mUdAoSwJ8Uw: Sign in to confirm you’re not a bot. This helps protect \
             our community. Use --cookies-from-browser or --cookies for the authentication."
        ));
        assert!(asks_for_sign_in(
            "ERROR: [vimeo] 1: This video is only available for registered users. Use \
             --cookies-from-browser or --cookies for the authentication."
        ));
        assert!(!asks_for_sign_in(
            "ERROR: [youtube] abc123: Video unavailable"
        ));
        assert!(!asks_for_sign_in(""));
    }

    /// The rules every array obeys.
    fn well_formed(a: &[String]) {
        let n = a.len();
        assert_eq!(a[n - 2], "--");
        assert_eq!(a[n - 1], URL);
        assert_eq!(a.iter().filter(|x| *x == "--").count(), 1);
        for x in &a[..n - 2] {
            assert!(x.starts_with("--"), "{x}");
        }
        for must in [
            "--ignore-config",
            "--no-exec",
            "--no-playlist",
            "--no-js-runtimes",
        ] {
            assert!(a.iter().any(|x| x == must), "{must}");
        }
        assert!(
            a.iter()
                .any(|x| x == "--ffmpeg-location=/opt/homebrew/bin/ffmpeg")
        );
        let off = a.iter().position(|x| x == "--no-js-runtimes").unwrap();
        let on = a
            .iter()
            .position(|x| x.starts_with("--js-runtimes="))
            .unwrap();
        assert!(off < on, "first switch every runtime off, then name ours");
        for never in [
            "--exec",
            "-P",
            "--paths",
            "--config-locations",
            "--cookies",
            "--batch-file",
            "-U",
            "--update",
        ] {
            assert!(
                !a.iter()
                    .any(|x| x == never || x.starts_with(&format!("{never}="))),
                "{never}"
            );
        }
    }

    #[test]
    fn the_probe() {
        let a = probe_args(&programs(), M, URL);
        well_formed(&a);
        assert_eq!(
            a,
            [
                "--ignore-config",
                "--no-exec",
                "--no-playlist",
                "--playlist-items=1",
                "--match-filters=!is_live",
                "--color=never",
                "--encoding=utf-8",
                "--no-js-runtimes",
                "--js-runtimes=deno:/opt/homebrew/bin/deno",
                "--ffmpeg-location=/opt/homebrew/bin/ffmpeg",
                "--skip-download",
                "--quiet",
                "--no-warnings",
                "--print=KN0123456789abcdef0123456789abcdef|id|%(id)j",
                "--print=KN0123456789abcdef0123456789abcdef|title|%(title)j",
                "--print=KN0123456789abcdef0123456789abcdef|channel|%(channel)j",
                "--print=KN0123456789abcdef0123456789abcdef|duration|%(duration)j",
                "--print=KN0123456789abcdef0123456789abcdef|language|%(language)j",
                "--print=KN0123456789abcdef0123456789abcdef|width|%(width)j",
                "--print=KN0123456789abcdef0123456789abcdef|height|%(height)j",
                "--print=KN0123456789abcdef0123456789abcdef|fps|%(fps)j",
                "--print=KN0123456789abcdef0123456789abcdef|subs|%(subtitles|)l",
                "--print=KN0123456789abcdef0123456789abcdef|auto|%(automatic_captions|)l",
                "--",
                URL,
            ]
        );
    }

    #[test]
    fn the_download() {
        let a = download_args(&programs(), M, 1080, URL);
        well_formed(&a);
        assert!(a.contains(&"--format-sort=res:1080".to_string()));
        assert!(
            a.contains(&"--output=video.%(ext)s".to_string()),
            "a fixed name, never a title"
        );
        assert!(a.contains(&format!("--print=after_move:{M}|file|%(filepath)j")));
        assert!(
            a.iter()
                .any(|x| x.starts_with(&format!("--progress-template=download:{M}|dl|")))
        );
        assert!(!a.iter().any(|x| x == "--skip-download"));
        // without a JavaScript runtime every runtime stays off
        let bare = Programs {
            js_runtime: None,
            ..programs()
        };
        let a = download_args(&bare, M, 720, URL);
        assert!(a.contains(&"--no-js-runtimes".to_string()));
        assert!(!a.iter().any(|x| x.starts_with("--js-runtimes=")));
        // a runtime we do not know is not passed on
        let odd = Programs {
            js_runtime: Some(("bun --exec".into(), "/x".into())),
            ..programs()
        };
        assert!(
            !download_args(&odd, M, 720, URL)
                .iter()
                .any(|x| x.starts_with("--js-runtimes="))
        );
    }

    #[test]
    fn the_subtitles() {
        let manual = Track {
            name: "de-DE".into(),
            kind: SourceKind::YoutubeManual,
        };
        let a = subtitle_args(&programs(), &manual, URL).unwrap();
        well_formed(&a);
        assert!(a.contains(&"--write-subs".to_string()));
        assert!(!a.contains(&"--write-auto-subs".to_string()));
        assert!(a.contains(&"--sub-langs=de-DE".to_string()));
        assert!(a.contains(&"--skip-download".to_string()));
        let auto = Track {
            name: "de-orig".into(),
            kind: SourceKind::YoutubeAuto,
        };
        let a = subtitle_args(&programs(), &auto, URL).unwrap();
        assert!(a.contains(&"--write-auto-subs".to_string()));
        assert_eq!(
            subtitle_file("de-orig").as_deref(),
            Some("subtitles.de-orig.vtt")
        );
        // a hostile track name reaches neither an argument nor a file name
        let bad = Track {
            name: "de --exec=x".into(),
            kind: SourceKind::YoutubeManual,
        };
        assert_eq!(subtitle_args(&programs(), &bad, URL), None);
        assert_eq!(subtitle_file("../x"), None);
        assert_eq!(subtitle_file("a/b"), None);
    }

    #[test]
    fn lines_of_the_probe() {
        let p = |rest: &str| parse_line(M, &format!("{M}|{rest}"));
        assert_eq!(
            p("id|\"nxG2eBmGImE\""),
            Some(Line::Id("nxG2eBmGImE".into()))
        );
        assert_eq!(p("id|\"../x\""), None);
        assert_eq!(
            p("title|\"Du brauchst keinen KI-Agenten. | Du brauchst\\neinen \\u202eOrdner.\""),
            Some(Line::Title(
                "Du brauchst keinen KI-Agenten. | Du brauchst einen Ordner.".into()
            ))
        );
        assert_eq!(
            p("channel|\"Sidney erkl\\u00e4rt KI\""),
            Some(Line::Channel("Sidney erklärt KI".into()))
        );
        assert_eq!(p("duration|1468"), Some(Line::Duration(1468.0)));
        assert_eq!(p("duration|null"), None);
        assert_eq!(p("duration|-5"), None);
        assert_eq!(
            p("language|\"de\""),
            Some(Line::Language(Some("de".into())))
        );
        assert_eq!(p("language|null"), Some(Line::Language(None)));
        assert_eq!(p("language|\"de; x\""), Some(Line::Language(None)));
        assert_eq!(p("width|1920"), Some(Line::Width(1920)));
        assert_eq!(p("fps|30.0"), Some(Line::Fps(30.0)));
        assert_eq!(p("subs|de-DE"), Some(Line::Subs(vec!["de-DE".into()])));
        assert_eq!(p("subs|"), Some(Line::Subs(vec![])));
        assert_eq!(
            p("auto|de-DE, ab, de-orig, --exec"),
            Some(Line::Auto(vec![
                "de-DE".into(),
                "ab".into(),
                "de-orig".into()
            ]))
        );
        assert_eq!(p("title|kein JSON"), None);
        assert_eq!(p("title|[1]"), None);
        assert_eq!(p("unknown|1"), None);
        let long = format!("\"{}\"", "ä".repeat(1000));
        let Some(Line::Title(t)) = p(&format!("title|{long}")) else {
            panic!()
        };
        assert_eq!(t.chars().count(), MAX_TITLE + 1);
    }

    #[test]
    fn lines_of_the_download() {
        let p = |rest: &str| parse_line(M, &format!("{M}|{rest}"));
        assert_eq!(
            p("dl|1048576|4194304|NA|524288.5"),
            Some(Line::Download {
                done: 1_048_576,
                total: 4_194_304,
                rate: 524_288
            })
        );
        assert_eq!(
            p("dl|100|NA|2000.7|NA"),
            Some(Line::Download {
                done: 100,
                total: 2000,
                rate: 0
            })
        );
        assert_eq!(
            p("dl|100|NA|NA|NA\r\n"),
            Some(Line::Download {
                done: 100,
                total: 0,
                rate: 0
            })
        );
        assert_eq!(p("dl|NA|NA|NA|NA"), None);
        assert_eq!(p("dl|1|2"), None);
        assert_eq!(p("pp|started"), Some(Line::Post));
        assert_eq!(
            p("file|\"/t/x/video.webm\""),
            Some(Line::File("/t/x/video.webm".into()))
        );
        assert_eq!(p("file|\"\""), None);
        assert_eq!(p("file|5"), None);
    }

    #[test]
    fn only_lines_behind_the_marker_count() {
        assert_eq!(parse_line(M, "id|\"abc\""), None);
        assert_eq!(parse_line(M, &format!("x{M}|id|\"abc\"")), None);
        assert_eq!(parse_line(M, "KNffff|id|\"abc\""), None);
        assert_eq!(parse_line(M, &format!("{M}id|\"abc\"")), None);
        assert_eq!(parse_line(M, "[download] 50% of 10MiB"), None);
        assert_eq!(parse_line(M, ""), None);
        let huge = format!("{M}|title|\"{}\"", "a".repeat(MAX_LINE));
        assert_eq!(parse_line(M, &huge), None);
    }

    #[test]
    fn the_error_text_is_one_bounded_line() {
        let err = "WARNING: etwas\nERROR: [youtube] abc: Video unavailable\u{1b}[0m\nmehr\n";
        assert_eq!(
            error_text(err),
            "ERROR: [youtube] abc: Video unavailable [0m"
        );
        assert_eq!(error_text("nur das\n\n"), "nur das");
        assert_eq!(error_text(""), "");
        assert_eq!(
            error_text(&format!("ERROR: {}", "x".repeat(1000)))
                .chars()
                .count(),
            MAX_ERROR + 1
        );
    }
}
