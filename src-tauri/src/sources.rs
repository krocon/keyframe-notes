//! Where a video comes from: a URL for yt-dlp, or a video file on this machine.
//!
//! A file only counts when the user chose it in the dialog of the system during this session
//! ([`PickedFiles`]) – the window cannot make up a path. In the manifest a file is its
//! `file://` address, so "the folder is ours" stays one comparison of `source.url`; the path
//! that is read always comes from the row (the dialog), never from a manifest.

use crate::target;
use crate::text::clean_line;
use crate::urls::{self, UrlReason};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use url::Url;

/// Containers a video may come in. No playlists, no scripts: ffmpeg follows what those say.
pub const VIDEO_EXTENSIONS: [&str; 15] = [
    "mp4", "m4v", "mov", "mkv", "webm", "avi", "mpg", "mpeg", "wmv", "flv", "ts", "mts", "m2ts",
    "3gp", "ogv",
];
/// Files remembered per session (more are not taken – nobody picks that many).
pub const MAX_PICKED: usize = 2000;
pub const MAX_PATH_BYTES: usize = 4096;

/// The files the user chose in the dialog, in memory only.
#[derive(Default)]
pub struct PickedFiles {
    inner: Mutex<HashSet<String>>,
}

impl PickedFiles {
    /// Remembers `path` (an absolute path as text). `false` when it cannot be a source.
    pub fn add(&self, path: &str) -> bool {
        let p = Path::new(path);
        if !p.is_absolute() || path.len() > MAX_PATH_BYTES || extension(p).is_none() {
            return false;
        }
        let mut set = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if set.len() >= MAX_PICKED && !set.contains(path) {
            return false;
        }
        set.insert(path.to_string());
        true
    }

    /// Whether exactly this text is a path the dialog handed out.
    pub fn contains(&self, raw: &str) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(raw)
    }
}

/// The source of one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The normalised URL (http/https).
    Url(String),
    File {
        path: PathBuf,
        /// Its `file://` address – what the manifest names.
        url: String,
    },
}

impl Source {
    /// What `source.url` of the manifest says.
    pub fn url(&self) -> &str {
        match self {
            Source::Url(u) => u,
            Source::File { url, .. } => url,
        }
    }

    pub fn file(&self) -> Option<&Path> {
        match self {
            Source::Url(_) => None,
            Source::File { path, .. } => Some(path),
        }
    }
}

/// Keep in sync with `SourceKind` in `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    Url,
    File,
}

/// The lower-case extension of a video file, when it is one we take.
pub fn extension(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    VIDEO_EXTENSIONS.contains(&ext.as_str()).then_some(ext)
}

/// The `file://` address of an absolute path.
pub fn file_url(path: &Path) -> Option<String> {
    if !path.is_absolute() {
        return None;
    }
    Url::from_file_path(path).ok().map(String::from)
}

/// Whether a manifest names a file (and not a web address) as its source.
pub fn is_file_url(url: &str) -> bool {
    url.starts_with("file://")
}

/// The title of a file: its name without the extension, as one harmless line.
pub fn title_of(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    clean_line(&stem, 300)
}

/// What a row names: a file the user picked (`picked` says so for exactly this text), else a
/// URL. A picked file that is gone – or no plain file any more – is `fileMissing`.
pub fn check(raw: &str, picked: &dyn Fn(&str) -> bool) -> Result<Source, UrlReason> {
    if !picked(raw) {
        return urls::check_one(raw).map(Source::Url);
    }
    let path = PathBuf::from(raw);
    // the user chose it: a link to a file is fine, a folder or a pipe is not
    let is_file = std::fs::metadata(&path).is_ok_and(|m| m.is_file());
    match (is_file, extension(&path), file_url(&path)) {
        (true, Some(_), Some(url)) => Ok(Source::File { path, url }),
        _ => Err(UrlReason::FileMissing),
    }
}

/// One file from the dialog, as the list shows it. Keep in sync with `PickedFile` in
/// `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedFile {
    /// The opaque text the window hands back as the source of the row.
    pub path: String,
    pub title: String,
    /// A target name from the file name; empty when nothing usable is left.
    pub suggested_name: String,
}

/// What a dialog gave. Keep in sync with `Picked` in `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    pub files: Vec<PickedFile>,
    /// Chosen, but not taken: no video file, or more than the list holds.
    pub skipped: usize,
}

/// Remembers the files of a dialog and describes them for the list. Files that cannot be a
/// source (no video extension, no text as a name, not there) are left out – and counted.
pub fn remember(picked: &PickedFiles, paths: &[PathBuf]) -> Picked {
    let files: Vec<PickedFile> = paths
        .iter()
        .filter_map(|p| {
            let text = p.to_str()?;
            let there = std::fs::metadata(p).is_ok_and(|m| m.is_file());
            (there && picked.add(text)).then(|| {
                let title = title_of(p);
                PickedFile {
                    path: text.to_string(),
                    suggested_name: target::suggest_name(&title),
                    title,
                }
            })
        })
        .collect();
    Picked {
        skipped: paths.len() - files.len(),
        files,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn only_video_containers_are_sources() {
        for ok in ["a.mp4", "/x/Vortrag.MKV", "b.webm", "c.Mov", "d.m2ts"] {
            assert!(extension(Path::new(ok)).is_some(), "{ok}");
        }
        assert_eq!(
            extension(Path::new("/x/Vortrag.MKV")).as_deref(),
            Some("mkv")
        );
        // playlists and scripts tell ffmpeg where to read – never taken
        for bad in [
            "a.m3u8",
            "a.txt",
            "a.sdp",
            "a.ffconcat",
            "a",
            "a.mp4.sh",
            ".mp4",
            "a.mp3",
        ] {
            assert!(extension(Path::new(bad)).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_file_is_its_address_in_the_manifest() {
        let url = file_url(Path::new("/Users/ü/Mein Video #1.mp4")).unwrap();
        assert_eq!(url, "file:///Users/%C3%BC/Mein%20Video%20%231.mp4");
        assert!(is_file_url(&url));
        assert!(!is_file_url("https://www.youtube.com/watch?v=x"));
        assert_eq!(file_url(Path::new("relativ.mp4")), None);
        assert_eq!(
            title_of(Path::new("/x/Mein\u{202e} Vortrag\n2026.final.mp4")),
            "Mein Vortrag 2026.final"
        );
        assert_eq!(title_of(Path::new("/")), "");
    }

    #[test]
    fn only_what_the_dialog_handed_out_is_read() {
        let d = tempdir().unwrap();
        let video = d.path().join("Mein Vortrag ü.mp4");
        std::fs::write(&video, b"x").unwrap();
        let other = d.path().join("anderes.mp4");
        std::fs::write(&other, b"x").unwrap();
        let picked = PickedFiles::default();
        let Picked { files, skipped } = remember(
            &picked,
            &[
                video.clone(),
                d.path().join("fehlt.mp4"),
                d.path().join("notiz.txt"),
            ],
        );
        assert_eq!(files.len(), 1, "only the video that is there");
        assert_eq!(skipped, 2, "and the window is told how many were left out");
        assert_eq!(files[0].path, video.to_str().unwrap());
        assert_eq!(files[0].title, "Mein Vortrag ü");
        assert_eq!(files[0].suggested_name, "mein-vortrag-ü");
        let is = |raw: &str| picked.contains(raw);
        // the picked file is a source
        let s = check(video.to_str().unwrap(), &is).unwrap();
        assert_eq!(s.file(), Some(video.as_path()));
        assert!(
            s.url().starts_with("file:///") && s.url().ends_with("Mein%20Vortrag%20%C3%BC.mp4")
        );
        // a path nobody picked is just text that is no URL – it is never looked at
        assert_eq!(check(other.to_str().unwrap(), &is), Err(UrlReason::Invalid));
        assert_eq!(
            check(&format!("{} ", video.display()), &is),
            Err(UrlReason::Invalid),
            "exactly the text of the dialog"
        );
        assert_eq!(check("file:///etc/passwd", &is), Err(UrlReason::Scheme));
        // a URL is a URL
        assert_eq!(
            check(" https://a.example/x ", &is),
            Ok(Source::Url("https://a.example/x".into()))
        );
        // the picked file is gone, or became a folder
        std::fs::remove_file(&video).unwrap();
        assert_eq!(
            check(video.to_str().unwrap(), &is),
            Err(UrlReason::FileMissing)
        );
        std::fs::create_dir(&video).unwrap();
        assert_eq!(
            check(video.to_str().unwrap(), &is),
            Err(UrlReason::FileMissing)
        );
    }

    #[test]
    fn what_is_remembered_is_bounded() {
        let picked = PickedFiles::default();
        assert!(!picked.add("relativ.mp4"));
        assert!(!picked.add("/x/skript.sh"));
        assert!(!picked.add(&format!("/{}.mp4", "x".repeat(MAX_PATH_BYTES))));
        for i in 0..MAX_PICKED {
            assert!(picked.add(&format!("/v/{i}.mp4")));
        }
        assert!(!picked.add("/v/einer-zu-viel.mp4"));
        assert!(picked.add("/v/0.mp4"), "one that is known stays known");
        assert!(picked.contains("/v/0.mp4") && !picked.contains("/v/einer-zu-viel.mp4"));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_the_user_picked_leads_to_its_file() {
        let d = tempdir().unwrap();
        let real = d.path().join("echt.mp4");
        std::fs::write(&real, b"x").unwrap();
        let link = d.path().join("verweis.mp4");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let dangling = d.path().join("leer.mp4");
        std::os::unix::fs::symlink(d.path().join("nichts"), &dangling).unwrap();
        let picked = PickedFiles::default();
        assert_eq!(remember(&picked, &[link.clone(), dangling]).files.len(), 1);
        assert!(check(link.to_str().unwrap(), &|r| picked.contains(r)).is_ok());
    }
}
