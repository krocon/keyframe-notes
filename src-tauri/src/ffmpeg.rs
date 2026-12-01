//! ffmpeg without a shell: the argument arrays. File names in them are ours (`video.<ext>`,
//! `slides/0001_…jpg`, files in `.tmp/`) – never a name from the network – and relative to
//! the folder of the video, which is the working folder of the process.

use crate::slides::{HEIGHT, SAMPLE_FPS, WIDTH};

fn base() -> Vec<String> {
    ["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]
        .map(String::from)
        .to_vec()
}

/// One input. It is read as a local file and nothing else: a video (also one the user picked
/// from the disk) may come from the network, and a file that is really a playlist must not
/// send ffmpeg to other addresses.
fn input(file: &str) -> [String; 4] {
    ["-protocol_whitelist", "file", "-i", file].map(String::from)
}

/// The video's file extension is one yt-dlp may give a video (`webm`, `mp4`, `mkv` …).
pub fn valid_video_file(name: &str) -> bool {
    name.strip_prefix("video.").is_some_and(|ext| {
        (1..=8).contains(&ext.len())
            && ext
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// Small grey frames as raw bytes on stdout: [`SAMPLE_FPS`] per second, each
/// [`WIDTH`] × [`HEIGHT`] values.
pub fn analysis_args(video: &str) -> Vec<String> {
    let mut a = base();
    a.extend(input(video));
    a.extend(["-an", "-sn", "-vf"].map(String::from));
    a.push(format!(
        "fps={SAMPLE_FPS},format=gray,scale={WIDTH}:{HEIGHT}:flags=area"
    ));
    a.extend(["-f", "rawvideo", "pipe:1"].map(String::from));
    a
}

/// The first sound track as 16 kHz mono 16-bit WAV into `out` – what a speech recogniser
/// reads without any decoder of its own.
pub fn audio_args(video: &str, out: &str) -> Vec<String> {
    let mut a = base();
    a.extend(input(video));
    a.extend(
        [
            "-vn",
            "-sn",
            "-dn",
            "-map",
            "0:a:0",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "pcm_s16le",
            "-f",
            "wav",
            out,
        ]
        .map(String::from),
    );
    a
}

/// One frame at `seconds` in full size as a JPEG of high quality into `out`.
pub fn frame_args(video: &str, seconds: f64, out: &str) -> Vec<String> {
    let t = if seconds.is_finite() && seconds > 0.0 {
        seconds
    } else {
        0.0
    };
    let mut a = base();
    a.extend(["-ss".to_string(), format!("{t:.3}")]);
    a.extend(input(video));
    a.extend(
        [
            "-frames:v",
            "1",
            "-q:v",
            "2",
            "-f",
            "image2",
            "-c:v",
            "mjpeg",
        ]
        .map(String::from),
    );
    a.push(out.to_string());
    a
}

/// A picture scaled down for an AI request: at most `long_edge` pixels wide or high.
pub fn scaled_args(picture: &str, long_edge: u32, out: &str) -> Vec<String> {
    let mut a = base();
    a.extend(input(picture));
    a.push("-vf".into());
    a.push(format!(
        "scale=w='min({long_edge},iw)':h='min({long_edge},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2"
    ));
    a.extend(
        [
            "-frames:v",
            "1",
            "-q:v",
            "4",
            "-f",
            "image2",
            "-c:v",
            "mjpeg",
        ]
        .map(String::from),
    );
    a.push(out.to_string());
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_analysis_reads_the_video_and_writes_raw_frames_to_stdout() {
        assert_eq!(
            analysis_args("video.webm"),
            [
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-y",
                "-protocol_whitelist",
                "file",
                "-i",
                "video.webm",
                "-an",
                "-sn",
                "-vf",
                "fps=2,format=gray,scale=160:90:flags=area",
                "-f",
                "rawvideo",
                "pipe:1"
            ]
        );
    }

    #[test]
    fn the_sound_for_a_speech_recogniser() {
        assert_eq!(
            audio_args("video.webm", ".tmp/audio.wav")[5..],
            [
                "-protocol_whitelist",
                "file",
                "-i",
                "video.webm",
                "-vn",
                "-sn",
                "-dn",
                "-map",
                "0:a:0",
                "-ac",
                "1",
                "-ar",
                "16000",
                "-c:a",
                "pcm_s16le",
                "-f",
                "wav",
                ".tmp/audio.wav"
            ]
        );
    }

    #[test]
    fn a_frame_and_a_scaled_picture() {
        assert_eq!(
            frame_args("video.mp4", 42.5, ".tmp/0001.jpg"),
            [
                "-hide_banner",
                "-loglevel",
                "error",
                "-nostdin",
                "-y",
                "-ss",
                "42.500",
                "-protocol_whitelist",
                "file",
                "-i",
                "video.mp4",
                "-frames:v",
                "1",
                "-q:v",
                "2",
                "-f",
                "image2",
                "-c:v",
                "mjpeg",
                ".tmp/0001.jpg"
            ]
        );
        assert_eq!(frame_args("video.mp4", f64::NAN, "o")[6], "0.000");
        assert_eq!(frame_args("video.mp4", -3.0, "o")[6], "0.000");
        let s = scaled_args("slides/0001_00-00-42.jpg", 1568, ".tmp/ai-01.jpg");
        assert_eq!(
            s[5..9],
            [
                "-protocol_whitelist",
                "file",
                "-i",
                "slides/0001_00-00-42.jpg"
            ]
        );
        assert!(s[10].contains("min(1568,iw)"));
        assert_eq!(s.last().unwrap(), ".tmp/ai-01.jpg");
    }

    #[test]
    fn only_a_plain_video_name_is_ours() {
        for ok in ["video.webm", "video.mp4", "video.mkv", "video.3gp"] {
            assert!(valid_video_file(ok), "{ok}");
        }
        for bad in [
            "video",
            "video.",
            "video.WEBM",
            "video.webm.part",
            "../video.mp4",
            "-i.mp4",
            "video.toolongext",
            "video.mp4 x",
        ] {
            assert!(!valid_video_file(bad), "{bad}");
        }
    }
}
