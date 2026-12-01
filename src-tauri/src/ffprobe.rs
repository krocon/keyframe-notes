//! ffprobe for a video file on this machine: what yt-dlp says about a video on the network
//! (duration, size, frame rate), read from the file itself. ffprobe is expected next to the
//! ffmpeg that was found – the same delivery, no search of its own (design 003).
//!
//! The file may come from the network: the input is restricted to the protocol `file`, and
//! what the program prints is bounded and parsed, never trusted.

use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const MAX_OUTPUT: usize = 1024 * 1024;

/// `ffprobe` in the folder of `ffmpeg` (Windows: `ffprobe.exe`), when it is a program there –
/// or, when ffmpeg is a link, in the folder it really lies in.
pub fn program_next_to(ffmpeg: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "ffprobe.exe"
    } else {
        "ffprobe"
    };
    let next_to = |program: &Path| {
        let candidate = program.parent()?.join(name);
        (candidate.is_absolute() && crate::tools::is_program(&candidate)).then_some(candidate)
    };
    next_to(ffmpeg).or_else(|| next_to(&ffmpeg.canonicalize().ok()?))
}

/// The arguments for one file. `None` when the path is not absolute (it could be read as an
/// option or a protocol).
pub fn args(file: &Path) -> Option<Vec<String>> {
    if !file.is_absolute() {
        return None;
    }
    let mut a: Vec<String> = [
        "-v",
        "error",
        "-hide_banner",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        crate::ffmpeg::VIDEO_FORMATS,
        "-print_format",
        "json",
        "-show_entries",
        "format=duration:stream=codec_type,width,height,avg_frame_rate:stream_disposition=attached_pic",
        "-i",
    ]
    .map(String::from)
    .to_vec();
    a.push(file.to_string_lossy().into_owned());
    Some(a)
}

/// What is known about a video file.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Facts {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// The file has a sound track.
    pub audio: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeError {
    TooLarge,
    /// No JSON of the shape ffprobe writes.
    Broken,
    /// The file has no moving picture (a sound file, a picture, a cover only).
    NoVideo,
}

#[derive(Deserialize, Default)]
struct Disposition {
    #[serde(default)]
    attached_pic: i64,
}

#[derive(Deserialize)]
struct Stream {
    #[serde(default)]
    codec_type: String,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    avg_frame_rate: String,
    #[serde(default)]
    disposition: Disposition,
}

#[derive(Deserialize, Default)]
struct Format {
    /// ffprobe prints numbers as text.
    #[serde(default)]
    duration: String,
}

#[derive(Deserialize)]
struct Output {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Format,
}

/// `25171/839` → 30.0; anything else → 0.
fn rate(text: &str) -> f64 {
    let Some((n, d)) = text.split_once('/') else {
        return 0.0;
    };
    match (n.trim().parse::<f64>(), d.trim().parse::<f64>()) {
        (Ok(n), Ok(d)) if d > 0.0 && n.is_finite() && n > 0.0 => {
            let fps = n / d;
            if fps.is_finite() && fps <= 1000.0 {
                (fps * 1000.0).round() / 1000.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

fn pixels(v: f64) -> u32 {
    if v.is_finite() && (1.0..=100_000.0).contains(&v) {
        v as u32
    } else {
        0
    }
}

/// Reads what ffprobe printed.
pub fn parse(bytes: &[u8]) -> Result<Facts, ProbeError> {
    if bytes.len() > MAX_OUTPUT {
        return Err(ProbeError::TooLarge);
    }
    let out: Output = serde_json::from_slice(bytes).map_err(|_| ProbeError::Broken)?;
    let video = out
        .streams
        .iter()
        .find(|s| s.codec_type == "video" && s.disposition.attached_pic == 0)
        .ok_or(ProbeError::NoVideo)?;
    let duration = out.format.duration.trim().parse::<f64>().unwrap_or(0.0);
    Ok(Facts {
        // at most 1000 hours – a number, not a promise of the file
        duration: if duration.is_finite() && (0.0..=3_600_000.0).contains(&duration) {
            duration
        } else {
            0.0
        },
        width: pixels(video.width),
        height: pixels(video.height),
        fps: rate(&video.avg_frame_rate),
        audio: out.streams.iter().any(|s| s.codec_type == "audio"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What ffprobe 9.1 printed for the test video (2026-12-01).
    const REAL: &str = r#"{"streams":[{"codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"25171/839","disposition":{"attached_pic":0}},{"codec_type":"audio","avg_frame_rate":"0/0","disposition":{"attached_pic":0}}],"format":{"duration":"1468.461000","tags":{}}}"#;

    #[test]
    fn the_arguments() {
        let a = args(Path::new("/Videos/Mein Vortrag ü.mp4")).unwrap();
        assert_eq!(a.last().unwrap(), "/Videos/Mein Vortrag ü.mp4");
        assert_eq!(a[a.len() - 2], "-i");
        // the file is read as a file – whatever it says inside
        let at = a.iter().position(|x| x == "-protocol_whitelist").unwrap();
        assert_eq!(a[at + 1], "file");
        assert!(at < a.len() - 2);
        // … and only as a video container, never as a script or a playlist
        let at = a.iter().position(|x| x == "-format_whitelist").unwrap();
        assert_eq!(a[at + 1], crate::ffmpeg::VIDEO_FORMATS);
        assert!(at < a.len() - 2);
        assert!(args(Path::new("video.mp4")).is_none());
        assert!(args(Path::new("-i")).is_none());
        assert!(args(Path::new("http://a.example/x.mp4")).is_none());
    }

    #[test]
    fn the_facts_of_a_video() {
        assert_eq!(
            parse(REAL.as_bytes()).unwrap(),
            Facts {
                duration: 1468.461,
                width: 1920,
                height: 1080,
                fps: 30.001,
                audio: true
            }
        );
        // a cover picture is no video; a file without sound says so
        let cover = r#"{"streams":[{"codec_type":"video","width":600,"height":600,"disposition":{"attached_pic":1}},
            {"codec_type":"video","width":1280,"height":720,"avg_frame_rate":"25/1","disposition":{"attached_pic":0}}],
            "format":{"duration":"12.5"}}"#;
        let f = parse(cover.as_bytes()).unwrap();
        assert_eq!(
            (f.width, f.height, f.fps, f.audio),
            (1280, 720, 25.0, false)
        );
    }

    #[test]
    fn hostile_output_is_bounded() {
        assert_eq!(parse(b"").unwrap_err(), ProbeError::Broken);
        assert_eq!(parse(b"{\"streams\": 5}").unwrap_err(), ProbeError::Broken);
        assert_eq!(
            parse(br#"{"streams":[{"codec_type":"audio"}],"format":{"duration":"3"}}"#)
                .unwrap_err(),
            ProbeError::NoVideo
        );
        assert_eq!(
            parse(br#"{"streams":[{"codec_type":"video","disposition":{"attached_pic":1}}]}"#)
                .unwrap_err(),
            ProbeError::NoVideo
        );
        assert_eq!(
            parse(&vec![b' '; MAX_OUTPUT + 1]).unwrap_err(),
            ProbeError::TooLarge
        );
        // numbers that are none
        let odd = r#"{"streams":[{"codec_type":"video","width":-4,"height":1e30,"avg_frame_rate":"1/0"}],
            "format":{"duration":"inf"}}"#;
        assert_eq!(parse(odd.as_bytes()).unwrap(), Facts::default());
        for (text, fps) in [
            ("30000/1001", 29.97),
            ("0/0", 0.0),
            ("abc", 0.0),
            ("1e9/1", 0.0),
            ("", 0.0),
        ] {
            assert_eq!(rate(text), fps, "{text}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn ffprobe_is_expected_next_to_ffmpeg() {
        let d = tempfile::tempdir().unwrap();
        let ffmpeg = d.path().join("ffmpeg");
        assert_eq!(program_next_to(&ffmpeg), None);
        // a file with that name that cannot be run is not a program
        std::fs::write(d.path().join("ffprobe"), "x").unwrap();
        assert_eq!(program_next_to(&ffmpeg), None);
        use std::os::unix::fs::PermissionsExt;
        let run = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(d.path().join("ffprobe"), run.clone()).unwrap();
        assert_eq!(program_next_to(&ffmpeg), Some(d.path().join("ffprobe")));
        // ffmpeg is a link into the folder of its delivery (Homebrew): ffprobe is there
        let cellar = d.path().join("cellar");
        std::fs::create_dir(&cellar).unwrap();
        for name in ["ffmpeg", "ffprobe"] {
            std::fs::write(cellar.join(name), "x").unwrap();
            std::fs::set_permissions(cellar.join(name), run.clone()).unwrap();
        }
        let bin = d.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        std::os::unix::fs::symlink(cellar.join("ffmpeg"), bin.join("ffmpeg")).unwrap();
        assert_eq!(
            program_next_to(&bin.join("ffmpeg")),
            Some(cellar.canonicalize().unwrap().join("ffprobe"))
        );
        assert_eq!(program_next_to(Path::new("ffmpeg")), None);
    }
}
