//! The target name of a video – the name of its folder below TARGET – and the check of a
//! whole list before anything starts. A target name is exactly one path component; the
//! frontend never builds a path from it, [`folder`] does.

use crate::manifest;
use crate::sources::{self, RowKind, Source};
use crate::urls::UrlReason;
use icu_normalizer::ComposingNormalizerBorrowed;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const MAX_NAME_CHARS: usize = 100;
pub const MAX_NAME_BYTES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NameReason {
    Empty,
    /// `/`, `\` or another character no file system takes in a name (`: * ? " < > |`).
    Character,
    /// `.`, `..` or only dots.
    Dots,
    Control,
    /// `CON`, `NUL`, `COM1` … – also with an ending.
    Reserved,
    TooLong,
    /// Blanks at the start or end, or a dot at the end (Windows drops them silently).
    Edge,
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Whether `name` is one safe folder name on macOS, Windows and Linux.
pub fn check_name(name: &str) -> Result<(), NameReason> {
    if name.is_empty() {
        return Err(NameReason::Empty);
    }
    if name
        .chars()
        .any(|c| c.is_control() || crate::text::is_bidi_control(c))
    {
        return Err(NameReason::Control);
    }
    if name.trim().is_empty() {
        return Err(NameReason::Empty);
    }
    if name
        .chars()
        .any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(NameReason::Character);
    }
    if name.chars().all(|c| c == '.') {
        return Err(NameReason::Dots);
    }
    if name != name.trim() || name.ends_with('.') {
        return Err(NameReason::Edge);
    }
    if name.chars().count() > MAX_NAME_CHARS || name.len() > MAX_NAME_BYTES {
        return Err(NameReason::TooLong);
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if RESERVED.contains(&stem.as_str()) {
        return Err(NameReason::Reserved);
    }
    Ok(())
}

/// The key two names share when they are the same folder on a file system that ignores case
/// and the Unicode form (APFS, NTFS).
pub fn name_key(name: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(name)
        .to_lowercase()
}

/// The folder of a video. `None` when the name is not valid – nothing is ever joined unchecked.
pub fn folder(target_dir: &Path, name: &str) -> Option<PathBuf> {
    check_name(name).ok().map(|()| target_dir.join(name))
}

/// A proposal for a target name from a title: lower case, words joined with `-`, only
/// letters and digits, at most 60 characters. Empty when nothing is left.
pub fn suggest_name(title: &str) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut dash = false;
    for c in name_key(title).chars() {
        if !c.is_alphanumeric() {
            dash = true;
            continue;
        }
        let join = dash && count > 0;
        if count + usize::from(join) + 1 > 60 {
            break;
        }
        if join {
            out.push('-');
            count += 1;
        }
        dash = false;
        out.push(c);
        count += 1;
    }
    let out = out.trim_end_matches('-').to_string();
    if check_name(&out).is_ok() {
        out
    } else {
        String::new()
    }
}

/// One row of the list as the window sends it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowInput {
    pub id: String,
    /// A URL – or the text of a file the user picked in the dialog (`sources.rs`).
    pub url: String,
    pub target_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TargetState {
    /// No folder yet.
    New,
    /// Our folder for this URL: finished stages are skipped.
    Resume,
    /// A folder that is not ours (or ours for another URL) – never touched.
    Foreign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TargetReason {
    Name(NameReason),
    /// Another row has the same name.
    Duplicate,
    /// The folder exists and is not ours.
    Exists,
    /// The manifest in the folder cannot be read (broken, or from a newer version).
    Manifest,
    /// TARGET itself is missing.
    DirMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowCheck {
    pub id: String,
    /// The normalised URL (for a file its `file://` address), when the source is valid.
    pub url: Option<String>,
    /// Whether the source is a URL or a file of this machine.
    pub kind: Option<RowKind>,
    pub url_reason: Option<UrlReason>,
    pub target_reason: Option<TargetReason>,
    pub target_state: Option<TargetState>,
    /// Nothing stands in the way of this row.
    pub ok: bool,
}

/// What state the folder `dir` is in for `url` (the normalised URL).
pub fn target_state(dir: &Path, url: &str) -> Result<TargetState, TargetReason> {
    match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(TargetState::New),
        Err(_) => return Err(TargetReason::Exists),
        // a link or a file with this name is never ours
        Ok(m) if !m.is_dir() => return Err(TargetReason::Exists),
        Ok(_) => {}
    }
    match manifest::load(dir) {
        Ok(Some(m)) if m.source.url == url => Ok(TargetState::Resume),
        Ok(_) => Err(TargetReason::Exists),
        Err(_) => Err(TargetReason::Manifest),
    }
}

/// Checks every row without the network: source, name, duplicates in the list, the folder.
/// `picked` says whether a text is a file the user chose in the dialog.
pub fn check_rows(
    target_dir: &Path,
    rows: &[RowInput],
    picked: &dyn Fn(&str) -> bool,
) -> Vec<RowCheck> {
    let dir_ok = target_dir.is_absolute() && target_dir.is_dir();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for row in rows {
        if check_name(&row.target_name).is_ok() {
            *seen.entry(name_key(&row.target_name)).or_default() += 1;
        }
    }
    rows.iter()
        .map(|row| {
            let (url, kind, url_reason) = match sources::check(&row.url, picked) {
                Ok(Source::Url(u)) => (Some(u), Some(RowKind::Url), None),
                Ok(Source::File { url, .. }) => (Some(url), Some(RowKind::File), None),
                Err(r) => (None, None, Some(r)),
            };
            let mut target_state_out = None;
            let target_reason = if let Err(r) = check_name(&row.target_name) {
                Some(TargetReason::Name(r))
            } else if seen.get(&name_key(&row.target_name)).copied().unwrap_or(0) > 1 {
                Some(TargetReason::Duplicate)
            } else if !dir_ok {
                Some(TargetReason::DirMissing)
            } else if let Some(u) = &url {
                match target_state(&target_dir.join(&row.target_name), u) {
                    Ok(s) => {
                        target_state_out = Some(s);
                        None
                    }
                    Err(r) => {
                        target_state_out = Some(TargetState::Foreign);
                        Some(r)
                    }
                }
            } else {
                None
            };
            RowCheck {
                id: row.id.clone(),
                ok: url.is_some() && target_reason.is_none(),
                url,
                kind,
                url_reason,
                target_reason,
                target_state: target_state_out,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use tempfile::tempdir;

    #[test]
    fn a_target_name_is_one_safe_folder_name() {
        for ok in [
            "kein-agent-nur-ordner",
            "Video 1",
            "-führender-bindestrich",
            "Überschrift ß 👍",
            "a.b",
            ".versteckt",
            "con-artist",
            "日本語",
        ] {
            assert_eq!(check_name(ok), Ok(()), "{ok:?}");
        }
        for (bad, why) in [
            ("", NameReason::Empty),
            ("   ", NameReason::Empty),
            ("a/b", NameReason::Character),
            ("a\\b", NameReason::Character),
            ("C:", NameReason::Character),
            ("was?", NameReason::Character),
            ("..", NameReason::Dots),
            (".", NameReason::Dots),
            ("...", NameReason::Dots),
            ("a\nb", NameReason::Control),
            ("a\u{0000}", NameReason::Control),
            ("a\u{202E}b", NameReason::Control),
            (" a", NameReason::Edge),
            ("a ", NameReason::Edge),
            ("a.", NameReason::Edge),
            ("CON", NameReason::Reserved),
            ("nul", NameReason::Reserved),
            ("Com1.txt", NameReason::Reserved),
            ("lpt9", NameReason::Reserved),
        ] {
            assert_eq!(check_name(bad), Err(why), "{bad:?}");
        }
        assert_eq!(check_name(&"a".repeat(MAX_NAME_CHARS)), Ok(()));
        assert_eq!(
            check_name(&"a".repeat(MAX_NAME_CHARS + 1)),
            Err(NameReason::TooLong)
        );
        assert_eq!(
            check_name(&"👍".repeat(60)),
            Err(NameReason::TooLong),
            "bytes"
        );
        assert_eq!(folder(Path::new("/t"), "../x"), None);
        assert_eq!(
            folder(Path::new("/t"), "x y"),
            Some(PathBuf::from("/t/x y"))
        );
    }

    #[test]
    fn names_that_are_the_same_folder_share_a_key() {
        assert_eq!(name_key("Video"), name_key("VIDEO"));
        // u + combining diaeresis and the single character ü
        assert_eq!(name_key("u\u{0308}ber"), name_key("ÜBER"));
        assert_ne!(name_key("a"), name_key("b"));
    }

    #[test]
    fn a_name_is_proposed_from_a_title() {
        assert_eq!(
            suggest_name("Du brauchst keinen KI-Agenten. Du brauchst einen Ordner."),
            "du-brauchst-keinen-ki-agenten-du-brauchst-einen-ordner"
        );
        assert_eq!(suggest_name("  Über/Größe: 100%  "), "über-größe-100");
        assert_eq!(suggest_name("../../etc"), "etc");
        assert_eq!(suggest_name("CON"), "");
        assert_eq!(suggest_name("???"), "");
        assert!(suggest_name(&"wort ".repeat(50)).chars().count() <= 60);
        assert!(!suggest_name(&"wort ".repeat(50)).ends_with('-'));
    }

    fn row(id: &str, url: &str, name: &str) -> RowInput {
        RowInput {
            id: id.into(),
            url: url.into(),
            target_name: name.into(),
        }
    }

    #[test]
    fn a_list_is_checked_row_by_row() {
        let d = tempdir().unwrap();
        let t = d.path();
        // ours for URL a, ours for another URL, a foreign folder, a file
        let ours = t.join("ours");
        std::fs::create_dir(&ours).unwrap();
        manifest::save(&ours, &Manifest::new("https://a.example/", "0.1.0", "now")).unwrap();
        let other = t.join("other");
        std::fs::create_dir(&other).unwrap();
        manifest::save(&other, &Manifest::new("https://b.example/", "0.1.0", "now")).unwrap();
        std::fs::create_dir(t.join("foreign")).unwrap();
        std::fs::write(t.join("foreign/holiday.jpg"), "x").unwrap();
        std::fs::write(t.join("a-file"), "x").unwrap();
        let broken = t.join("broken");
        std::fs::create_dir(&broken).unwrap();
        std::fs::write(broken.join(manifest::FILE_NAME), "{").unwrap();

        let rows = [
            row("1", "https://a.example", "new"),
            row("2", "https://a.example", "ours"),
            row("3", "https://a.example", "other"),
            row("4", "https://a.example", "foreign"),
            row("5", "https://a.example", "a-file"),
            row("6", "htps://kaputt", ""),
            row("7", "https://a.example", "Doppelt"),
            row("8", "https://c.example", "doppelt"),
            row("9", "", "leer"),
            row("10", "https://a.example", "broken"),
        ];
        let c = check_rows(t, &rows, &|_| false);
        let brief: Vec<_> = c
            .iter()
            .map(|r| (r.ok, r.target_reason, r.target_state))
            .collect();
        assert_eq!(
            brief,
            [
                (true, None, Some(TargetState::New)),
                (true, None, Some(TargetState::Resume)),
                (
                    false,
                    Some(TargetReason::Exists),
                    Some(TargetState::Foreign)
                ),
                (
                    false,
                    Some(TargetReason::Exists),
                    Some(TargetState::Foreign)
                ),
                (
                    false,
                    Some(TargetReason::Exists),
                    Some(TargetState::Foreign)
                ),
                (false, Some(TargetReason::Name(NameReason::Empty)), None),
                (false, Some(TargetReason::Duplicate), None),
                (false, Some(TargetReason::Duplicate), None),
                (false, None, None),
                (
                    false,
                    Some(TargetReason::Manifest),
                    Some(TargetState::Foreign)
                ),
            ]
        );
        assert_eq!(c[0].url.as_deref(), Some("https://a.example/"));
        assert_eq!(c[5].url_reason, Some(UrlReason::Scheme));
        assert_eq!(c[8].url_reason, Some(UrlReason::Empty));
        // the foreign folder is exactly as it was
        assert_eq!(std::fs::read_dir(t.join("foreign")).unwrap().count(), 1);
        let json = serde_json::to_value(&c[5]).unwrap();
        assert_eq!(json["targetReason"]["name"], "empty");
        assert_eq!(json["urlReason"], "scheme");
    }

    #[test]
    fn a_picked_file_is_a_source_like_a_url() {
        let d = tempdir().unwrap();
        let target = d.path().join("ziel");
        std::fs::create_dir(&target).unwrap();
        let video = d.path().join("Mein Vortrag.mp4");
        std::fs::write(&video, b"x").unwrap();
        let text = video.to_str().unwrap();
        let rows = [
            row("1", text, "vortrag"),
            row("2", "https://a.example/x", "netz"),
        ];
        let picked = |raw: &str| raw == text;
        let c = check_rows(&target, &rows, &picked);
        assert!(c[0].ok && c[1].ok);
        assert_eq!(c[0].kind, Some(RowKind::File));
        assert_eq!(c[1].kind, Some(RowKind::Url));
        let url = c[0].url.clone().unwrap();
        assert!(url.starts_with("file:///") && url.ends_with("/Mein%20Vortrag.mp4"));
        assert_eq!(c[0].target_state, Some(TargetState::New));
        let json = serde_json::to_value(&c[0]).unwrap();
        assert_eq!(json["kind"], "file");
        // the folder of this file is ours for this file only
        let dir = target.join("vortrag");
        std::fs::create_dir(&dir).unwrap();
        manifest::save(&dir, &manifest::Manifest::new(&url, "0.1.0", "now")).unwrap();
        let c = check_rows(&target, &rows, &picked);
        assert_eq!(c[0].target_state, Some(TargetState::Resume));
        let c = check_rows(
            &target,
            &[row("1", "https://a.example/x", "vortrag")],
            &picked,
        );
        assert_eq!(c[0].target_reason, Some(TargetReason::Exists));
        // not picked: no source at all – and the file is gone: it says so
        let c = check_rows(&target, &rows, &|_| false);
        assert_eq!(
            (c[0].kind, c[0].url_reason),
            (None, Some(UrlReason::Invalid))
        );
        std::fs::remove_file(&video).unwrap();
        let c = check_rows(&target, &rows, &picked);
        assert_eq!(c[0].url_reason, Some(UrlReason::FileMissing));
        assert_eq!(
            serde_json::to_value(&c[0]).unwrap()["urlReason"],
            "fileMissing"
        );
    }

    #[test]
    fn without_a_target_folder_nothing_is_fine() {
        let d = tempdir().unwrap();
        let c = check_rows(
            &d.path().join("missing"),
            &[row("1", "https://a.example", "x")],
            &|_| false,
        );
        assert_eq!(c[0].target_reason, Some(TargetReason::DirMissing));
        assert!(!c[0].ok);
        let c = check_rows(
            Path::new("relative"),
            &[row("1", "https://a.example", "x")],
            &|_| false,
        );
        assert_eq!(c[0].target_reason, Some(TargetReason::DirMissing));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_with_the_name_is_never_ours() {
        let d = tempdir().unwrap();
        let real = d.path().join("real");
        std::fs::create_dir(&real).unwrap();
        manifest::save(&real, &Manifest::new("https://a.example/", "0.1.0", "now")).unwrap();
        std::os::unix::fs::symlink(&real, d.path().join("link")).unwrap();
        assert_eq!(
            target_state(&d.path().join("link"), "https://a.example/"),
            Err(TargetReason::Exists)
        );
    }
}
