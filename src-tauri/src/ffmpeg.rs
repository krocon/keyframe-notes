//! ffmpeg without a shell: the argument arrays. File names in them are ours (`video.<ext>`,
//! `slides/0001_…jpg`, files in `.tmp/`) – never a name from the network – and relative to
//! the folder of the video, which is the working folder of the process.

use crate::slides::{HEIGHT, SAMPLE_FPS, WIDTH};

fn base() -> Vec<String> {
    ["-hide_banner", "-loglevel", "error", "-nostdin", "-y"]
        .map(String::from)
        .to_vec()
}

/// The demuxers a video may be read with – the containers of [`crate::sources::VIDEO_EXTENSIONS`].
/// ffmpeg chooses the demuxer by the content of a file, not by its name: without this list a
/// script (`ffconcat`) or a playlist named `video.mp4` would be followed to other files.
pub const VIDEO_FORMATS: &str = "matroska,webm,mov,mp4,avi,mpeg,mpegts,asf,flv,ogg";
/// The demuxer of a slide picture.
pub const PICTURE_FORMATS: &str = "image2";

fn restricted(formats: &str, file: &str) -> [String; 6] {
    [
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        formats,
        "-i",
        file,
    ]
    .map(String::from)
}

/// One video input. It is read as a local file in a container format and nothing else: a
/// video (also one the user picked from the disk) may come from the network, and a file that
/// is really a playlist or a script must not send ffmpeg to other addresses or files.
fn input(file: &str) -> [String; 6] {
    restricted(VIDEO_FORMATS, file)
}

/// One picture of ours as input.
fn picture_input(file: &str) -> [String; 6] {
    restricted(PICTURE_FORMATS, file)
}

/// `video.<ext>` with the extension of a video container (`webm`, `mp4`, `mkv` …) – never a
/// name ffmpeg would take for a playlist or a script, whatever a manifest says.
pub fn valid_video_file(name: &str) -> bool {
    name.strip_prefix("video.")
        .is_some_and(|ext| crate::sources::VIDEO_EXTENSIONS.contains(&ext))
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
    a.extend(picture_input(picture));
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
                "-format_whitelist",
                VIDEO_FORMATS,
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

    /// ffmpeg chooses how to read a file by its content, not by its name: every input says
    /// which formats it may be – a video container, or a picture. A script or playlist with
    /// the name of a video is refused ("Format not on whitelist", measured with ffmpeg 9.1).
    #[test]
    fn every_input_is_a_local_file_of_a_known_format() {
        let video = |a: &[String]| {
            let i = a.iter().position(|x| x == "-i").unwrap();
            a[i - 4..i].join(" ")
        };
        let containers = "-protocol_whitelist file -format_whitelist matroska,webm,mov,mp4,avi,mpeg,mpegts,asf,flv,ogg";
        assert_eq!(video(&analysis_args("video.webm")), containers);
        assert_eq!(video(&frame_args("video.mp4", 1.0, "o.jpg")), containers);
        assert_eq!(video(&audio_args("video.mkv", "o.wav")), containers);
        assert_eq!(
            video(&scaled_args("slides/0001_00-00-42.jpg", 480, "o.jpg")),
            "-protocol_whitelist file -format_whitelist image2"
        );
    }

    #[test]
    fn the_sound_for_a_speech_recogniser() {
        assert_eq!(
            audio_args("video.webm", ".tmp/audio.wav")[5..],
            [
                "-protocol_whitelist",
                "file",
                "-format_whitelist",
                VIDEO_FORMATS,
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
                "-format_whitelist",
                VIDEO_FORMATS,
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
            s[5..11],
            [
                "-protocol_whitelist",
                "file",
                "-format_whitelist",
                PICTURE_FORMATS,
                "-i",
                "slides/0001_00-00-42.jpg"
            ]
        );
        assert!(s[12].contains("min(1568,iw)"));
        assert_eq!(s.last().unwrap(), ".tmp/ai-01.jpg");
    }

    #[test]
    fn only_a_plain_video_name_is_ours() {
        for ok in ["video.webm", "video.mp4", "video.mkv", "video.3gp"] {
            assert!(valid_video_file(ok), "{ok}");
        }
        // a name ffmpeg would read as a playlist or a script – also when a manifest says so
        for script in [
            "video.m3u8",
            "video.ffconcat",
            "video.sdp",
            "video.mpd",
            "video.txt",
        ] {
            assert!(!valid_video_file(script), "{script}");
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
