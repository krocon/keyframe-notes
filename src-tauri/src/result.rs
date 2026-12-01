//! What the window shows of a finished (or half finished) video: its stages, its slides and
//! its texts. The window names things **by kind** (`summary`, slide number) – every path is
//! built here from TARGET + target name + a fixed file name.
//!
//! Slide pictures reach the window through the scheme `knslide` and a random token per
//! picture; a token only ever leads to a slide file of a folder that was loaded.
//! The mechanism follows Files and Folders (`preview/`, scheme `fnfpreview`).

use crate::error::{AppError, AppErrorCode};
use crate::fs_atomic::is_plain_file;
use crate::manifest::{self, StageId, StageState};
use crate::notes::Numbers;
use crate::pipeline::{self, MAX_TEXT_FILE, valid_slide_file};
use crate::target;
use crate::text::new_marker;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const SCHEME: &str = "knslide";
pub const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
/// Folders whose tokens are kept (the oldest are forgotten first).
const MAX_FOLDERS: usize = 8;

/// The texts of a video folder. Keep in sync with `ArtefactKind` in
/// `src/app/core/results/results.models.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArtefactKind {
    Notes,
    Transcript,
    Summary,
    VisualStyle,
    RemakePrompt,
    SummaryRequest,
    RemakeRequest,
    SlideReviewRequest,
    VisualStyleRequest,
}

impl ArtefactKind {
    pub const ALL: [ArtefactKind; 9] = [
        ArtefactKind::Notes,
        ArtefactKind::Transcript,
        ArtefactKind::Summary,
        ArtefactKind::VisualStyle,
        ArtefactKind::RemakePrompt,
        ArtefactKind::SummaryRequest,
        ArtefactKind::RemakeRequest,
        ArtefactKind::SlideReviewRequest,
        ArtefactKind::VisualStyleRequest,
    ];

    /// The fixed place of the file inside the folder of a video.
    pub fn file(self, dir: &Path) -> PathBuf {
        match self {
            ArtefactKind::Notes => dir.join("notes.md"),
            ArtefactKind::Transcript => dir.join("transcript.md"),
            ArtefactKind::Summary => dir.join("summary.md"),
            ArtefactKind::VisualStyle => dir.join("visual-style.md"),
            ArtefactKind::RemakePrompt => dir.join("remake-prompt.md"),
            ArtefactKind::SummaryRequest => dir.join("ai").join("summary.request.md"),
            ArtefactKind::RemakeRequest => dir.join("ai").join("remake.request.md"),
            ArtefactKind::SlideReviewRequest => dir.join("ai").join("slide-review.request.md"),
            ArtefactKind::VisualStyleRequest => dir.join("ai").join("visual-style.request.md"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageView {
    pub state: StageState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The error code of a failed stage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideView {
    pub n: usize,
    pub time: f64,
    pub stand_seconds: f64,
    /// `knslide://localhost/<token>` – shown as an image, never taken apart.
    pub image_url: String,
    /// The small picture for tables and grids (the full one when there is no preview).
    pub thumb_url: String,
    /// The text spoken while the slide stands (empty for a slide that is sorted out: its
    /// text belongs to the slide before).
    pub text: String,
    /// The user sorted the slide out.
    pub excluded: bool,
    /// What an AI says the picture shows (`slide`, `title`, `speaker`, `other`), if it looked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<crate::slides::SlideKind>,
    /// One of the pages that show best how the video is made.
    pub key: bool,
}

/// Keep in sync with `VideoResult` in `src/app/core/results/results.models.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoResult {
    pub target_name: String,
    pub url: String,
    pub title: String,
    pub channel: String,
    pub duration_seconds: f64,
    pub language: Option<String>,
    pub stages: HashMap<StageId, StageView>,
    pub slides: Vec<SlideView>,
    pub numbers: Option<Numbers>,
    /// The texts that exist.
    pub artefacts: Vec<ArtefactKind>,
    /// The texts the user saved by hand – no run writes over them.
    pub edited: Vec<ArtefactKind>,
}

/// The tokens of the slide pictures, in memory only.
#[derive(Default)]
pub struct SlideTokens {
    inner: Mutex<TokenMap>,
}

/// What a file was when its token was handed out: size and time of its last change.
type Stamp = Option<(u64, std::time::SystemTime)>;

fn stamp(file: &Path) -> Stamp {
    let m = std::fs::symlink_metadata(file).ok()?;
    Some((m.len(), m.modified().ok()?))
}

struct Issued {
    file: PathBuf,
    stamp: Stamp,
    token: String,
}

#[derive(Default)]
struct TokenMap {
    by_token: HashMap<String, PathBuf>,
    /// Folder → what was handed out for it, oldest folder first.
    folders: VecDeque<(PathBuf, Vec<Issued>)>,
}

impl SlideTokens {
    /// The tokens for the slide files of `dir`, in the order of `files`. A file that is the
    /// same as at the last call (path, size, time of change) keeps its token – its address in
    /// the window stays, and nothing is loaded again. Every other token of the folder stops
    /// working: a picture that was written anew gets a new address.
    fn issue(&self, dir: &Path, files: &[PathBuf]) -> Vec<String> {
        let mut m = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut old = match m.folders.iter().position(|(d, _)| d == dir) {
            Some(i) => m.folders.remove(i).map(|(_, v)| v).unwrap_or_default(),
            None => Vec::new(),
        };
        while m.folders.len() >= MAX_FOLDERS {
            if let Some((_, gone)) = m.folders.pop_front() {
                for i in gone {
                    m.by_token.remove(&i.token);
                }
            }
        }
        let mut issued = Vec::with_capacity(files.len());
        for file in files {
            let now = stamp(file);
            let kept = old
                .iter()
                .position(|i| &i.file == file && now.is_some() && i.stamp == now)
                // in order: the same file twice (picture and preview of a folder without
                // previews) keeps its two addresses the same way round
                .map(|i| old.remove(i));
            issued.push(kept.unwrap_or_else(|| Issued {
                file: file.clone(),
                stamp: now,
                token: new_marker(),
            }));
        }
        for i in old {
            m.by_token.remove(&i.token);
        }
        let tokens: Vec<String> = issued.iter().map(|i| i.token.clone()).collect();
        for i in &issued {
            m.by_token.insert(i.token.clone(), i.file.clone());
        }
        m.folders.push_back((dir.to_path_buf(), issued));
        tokens
    }

    fn file(&self, token: &str) -> Option<PathBuf> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .by_token
            .get(token)
            .cloned()
    }

    /// The bytes of the picture behind the path of a request (`/<token>`).
    pub fn serve(&self, request_path: &str) -> Option<Vec<u8>> {
        let token = request_path.trim_start_matches('/');
        let file = self.file(token)?;
        // a slide that was swapped for a link since the token was handed out is not served
        if !is_plain_file(&file) {
            return None;
        }
        let f = std::fs::File::open(&file).ok()?;
        let mut bytes = Vec::new();
        f.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes).ok()?;
        (bytes.len() as u64 <= MAX_IMAGE_BYTES).then_some(bytes)
    }
}

/// The address of a token for the WebView of this system.
pub fn image_url(token: &str) -> String {
    if cfg!(any(windows, target_os = "android")) {
        format!("http://{SCHEME}.localhost/{token}")
    } else {
        format!("{SCHEME}://localhost/{token}")
    }
}

fn folder(target_dir: &str, name: &str) -> Result<PathBuf, AppError> {
    let base = Path::new(target_dir);
    if !base.is_absolute() {
        return Err(AppError::new(
            AppErrorCode::TargetDirMissing,
            "The target folder is missing",
            None,
        ));
    }
    target::folder(base, name).ok_or_else(|| {
        AppError::new(
            AppErrorCode::InvalidTargetName,
            "The target name is not valid",
            None,
        )
    })
}

/// What is in the folder of a video. `Ok(None)`: no folder of ours with this name.
pub fn load_result(
    target_dir: &str,
    name: &str,
    tokens: &SlideTokens,
) -> Result<Option<VideoResult>, AppError> {
    let dir = folder(target_dir, name)?;
    if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return Ok(None);
    }
    let Some(m) = manifest::load(&dir)? else {
        return Ok(None);
    };
    let transcript = if m.is_done(StageId::Transcript) {
        pipeline::read_transcript(&dir).ok().flatten()
    } else {
        None
    };
    // `slides/` and `slides/thumbs/` are folders of ours – a link with such a name leads out
    // of the folder, and what lies there is never shown
    let real_dir = |p: &Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let folder = dir.join("slides");
    let infos = if m.is_done(StageId::Slides) && real_dir(&folder) {
        pipeline::read_slides(&dir).unwrap_or_default()
    } else {
        Vec::new()
    };
    let previews_dir = Some(folder.join("thumbs")).filter(|p| real_dir(p));
    // every slide has two addresses: the picture and its preview (the picture itself when
    // there is none – a folder written before previews existed)
    let mut files: Vec<PathBuf> = infos.iter().map(|s| folder.join(&s.file)).collect();
    files.extend(infos.iter().map(|s| {
        previews_dir
            .as_ref()
            .map(|t| t.join(&s.file))
            .filter(|thumb| is_plain_file(thumb))
            .unwrap_or_else(|| folder.join(&s.file))
    }));
    let issued = tokens.issue(&dir, &files);
    let (pictures, previews) = issued.split_at(infos.len());
    // the text is dealt out among the slides that stay; one that is sorted out has none
    let kept = pipeline::included(infos.clone());
    let segments = transcript.as_ref().map_or(&[][..], |t| &t.segments);
    let (_, texts) = crate::notes::texts_per_slide(&kept, segments);
    let mut text_of: HashMap<usize, String> = kept.iter().map(|s| s.n).zip(texts).collect();
    let slides = infos
        .iter()
        .zip(pictures.iter().zip(previews))
        .map(|(s, (picture, preview))| SlideView {
            n: s.n,
            time: s.time,
            stand_seconds: s.stand_seconds,
            image_url: image_url(picture),
            thumb_url: image_url(preview),
            text: text_of.remove(&s.n).unwrap_or_default(),
            excluded: s.excluded,
            kind: s.kind,
            key: s.key,
        })
        .collect();
    let stages = StageId::ALL
        .iter()
        .map(|id| {
            let r = m.stage(*id);
            (
                *id,
                StageView {
                    state: r.state,
                    reason: r.reason.clone(),
                    error: r.error.clone(),
                },
            )
        })
        .collect();
    let numbers = (transcript.is_some() || !infos.is_empty())
        .then(|| pipeline::numbers_of(&m, transcript.as_ref(), &kept));
    Ok(Some(VideoResult {
        target_name: name.to_string(),
        url: m.source.url.clone(),
        title: m.video.title.clone(),
        channel: m.video.channel.clone(),
        duration_seconds: m.video.duration_seconds,
        language: m.video.language.clone(),
        stages,
        slides,
        numbers,
        artefacts: ArtefactKind::ALL
            .into_iter()
            .filter(|k| is_plain_file(&k.file(&dir)))
            .collect(),
        edited: ArtefactKind::ALL
            .into_iter()
            .filter(|k| {
                crate::edit::stage_of(*k).is_some_and(|stage| crate::edit::is_edited(&m, stage))
            })
            .collect(),
    }))
}

/// One of the texts of a video folder (at most 4 MiB, UTF-8 with replacement characters).
pub fn read_artefact(target_dir: &str, name: &str, kind: ArtefactKind) -> Result<String, AppError> {
    let dir = folder(target_dir, name)?;
    // only a folder of ours is read
    if manifest::load(&dir)?.is_none() {
        return Err(AppError::new(
            AppErrorCode::NotFound,
            "No folder of ours with this name",
            Some(&dir),
        ));
    }
    let file = kind.file(&dir);
    // a link or a pipe with this name is never opened
    if !is_plain_file(&file) {
        return Err(AppError::new(
            AppErrorCode::NotFound,
            "There is no such text",
            Some(&file),
        ));
    }
    let f = std::fs::File::open(&file).map_err(|e| AppError::from_io(&e, &file))?;
    let mut bytes = Vec::new();
    f.take(MAX_TEXT_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| AppError::from_io(&e, &file))?;
    if bytes.len() as u64 > MAX_TEXT_FILE {
        return Err(AppError::new(
            AppErrorCode::TooMany,
            "The file is too large",
            Some(&file),
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The folder "Show folder" reveals: the folder of a video when it is **ours** (a real folder
/// with a manifest), else TARGET. A name alone never picks a folder – otherwise the window
/// could point the file manager at anything that happens to be there.
pub fn folder_to_show(target_dir: &str, name: Option<&str>) -> Result<PathBuf, AppError> {
    let base = Path::new(target_dir);
    if !base.is_absolute() || !base.is_dir() {
        return Err(AppError::new(
            AppErrorCode::TargetDirMissing,
            "The target folder is missing",
            None,
        ));
    }
    Ok(name
        .and_then(|n| target::folder(base, n))
        .filter(|d| std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()))
        .filter(|d| matches!(manifest::load(d), Ok(Some(_))))
        .unwrap_or_else(|| base.to_path_buf()))
}

/// Whether a slide file name inside a manifest's folder is one of ours (for the scheme).
pub fn is_slide(name: &str) -> bool {
    valid_slide_file(name)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::pipeline::tests::{ANALYSIS, Fixture, SUMMARY, URL, fixed, url_source};
    use crate::pipeline::{Progress, Reporter, run_video};
    use crate::proc::Cancel;

    struct Quiet;
    impl Reporter for Quiet {
        fn stage(&self, _: StageId, _: StageState, _: Option<Progress>, _: Option<&AppError>) {}
        fn video(&self, _: &str, _: f64) {}
    }

    fn finished() -> Fixture {
        let f = Fixture::new();
        let env = f.env(Some(fixed(vec![Ok(SUMMARY.into()), Ok(ANALYSIS.into())])));
        assert_eq!(
            run_video(
                &env,
                &f.target,
                "v ü",
                &url_source(),
                &Cancel::new(),
                &Quiet
            )
            .unwrap(),
            None
        );
        f
    }

    #[test]
    fn a_finished_video() {
        let f = finished();
        let t = f.target.to_string_lossy().into_owned();
        let tokens = SlideTokens::default();
        let r = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        assert_eq!(
            (r.target_name.as_str(), r.url.as_str(), r.title.as_str()),
            ("v ü", URL, "Ein Probe-Video | mit Strich")
        );
        assert_eq!(r.duration_seconds, 9.0);
        assert_eq!(r.stages.len(), 9);
        assert!(r.stages.values().all(|s| s.state == StageState::Done));
        assert_eq!(r.artefacts, ArtefactKind::ALL);
        let n = r.numbers.as_ref().unwrap();
        assert_eq!((n.words, n.slides, n.mean_stand_seconds), (24, 3, 3.0));
        assert_eq!(r.slides.len(), 3);
        assert_eq!(
            (r.slides[1].n, r.slides[1].time, r.slides[1].stand_seconds),
            (2, 3.0, 3.0)
        );
        assert_eq!(
            r.slides[1].text,
            "hier steht die zweite Seite mit ihrem eigenen Text."
        );
        // the picture comes through its token – and only through it
        let url = &r.slides[0].image_url;
        let token = url.rsplit('/').next().unwrap();
        assert!(
            url.starts_with("knslide://localhost/KN")
                || url.starts_with("http://knslide.localhost/KN")
        );
        let served = String::from_utf8(tokens.serve(&format!("/{token}")).unwrap()).unwrap();
        assert!(
            served.starts_with("JPEG .tmp/w-KN") && served.ends_with("/slides/0001_00-00-00.jpg"),
            "{served}"
        );
        // the small picture has an address of its own
        let thumb = r.slides[0].thumb_url.rsplit('/').next().unwrap();
        assert_ne!(thumb, token);
        let served = String::from_utf8(tokens.serve(&format!("/{thumb}")).unwrap()).unwrap();
        assert!(
            served.ends_with("/slides/thumbs/0001_00-00-00.jpg"),
            "{served}"
        );
        assert!(r.slides.iter().all(|s| !s.excluded));
        assert!(r.edited.is_empty());
        for bad in [
            "/",
            "/KN00",
            "/../../etc/passwd",
            "/slides/0001_00-00-00.jpg",
            "",
        ] {
            assert_eq!(tokens.serve(bad), None, "{bad}");
        }
        // loading again: a picture that is the same keeps its address – nothing flickers
        let again = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        assert_eq!(again.slides[0].image_url, r.slides[0].image_url);
        assert!(tokens.serve(&format!("/{token}")).is_some());
        // a picture that was written anew gets a new address, and the old one stops working
        std::fs::write(
            f.dir("v ü").join("slides/0001_00-00-00.jpg"),
            "another picture",
        )
        .unwrap();
        let again = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        assert_ne!(again.slides[0].image_url, r.slides[0].image_url);
        assert_eq!(again.slides[1].image_url, r.slides[1].image_url);
        assert_eq!(tokens.serve(&format!("/{token}")), None);
        // the wire format
        let json = serde_json::to_value(&again).unwrap();
        assert_eq!(json["stages"]["remakePrompt"]["state"], "done");
        assert_eq!(json["slides"][0]["standSeconds"], 3.0);
        assert_eq!(json["numbers"]["wordsPerMinute"], 160.0);
        assert_eq!(json["artefacts"][3], "visualStyle");
        assert_eq!(json["artefacts"][4], "remakePrompt");
    }

    #[test]
    fn slides_that_are_sorted_out_and_texts_that_were_edited() {
        let f = finished();
        let t = f.target.to_string_lossy().into_owned();
        let tokens = SlideTokens::default();
        crate::edit::set_slides_excluded(&t, "v ü", &[2], true).unwrap();
        crate::edit::save_artefact(&t, "v ü", ArtefactKind::Summary, "meins").unwrap();
        let r = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        // the grid shows every slide; the one that is sorted out says so and has no text
        assert_eq!(r.slides.len(), 3);
        assert_eq!(
            r.slides.iter().map(|s| s.excluded).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(r.slides[1].text, "");
        assert_eq!(
            r.slides[0].text,
            "Willkommen zu diesem Probevideo über Ordner, hier steht die zweite Seite mit ihrem eigenen Text.",
            "its text belongs to the slide before"
        );
        assert!(
            tokens
                .serve(r.slides[1].image_url.rsplit_once("localhost").unwrap().1)
                .is_some()
        );
        // the numbers count what stays
        let n = r.numbers.as_ref().unwrap();
        assert_eq!((n.slides, n.mean_stand_seconds), (2, 3.0));
        assert_eq!(r.edited, [ArtefactKind::Summary]);
        let json = serde_json::to_value(&r).unwrap();
        assert_eq!(json["slides"][1]["excluded"], true);
        assert!(
            json["slides"][1]["thumbUrl"]
                .as_str()
                .unwrap()
                .contains("/KN")
        );
        assert_eq!(json["edited"], serde_json::json!(["summary"]));
        // a folder without previews: the address of the preview leads to the picture
        let thumbs = f.dir("v ü").join("slides/thumbs");
        std::fs::remove_dir_all(&thumbs).unwrap();
        let r = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        let thumb = r.slides[0].thumb_url.rsplit('/').next().unwrap();
        let served = String::from_utf8(tokens.serve(&format!("/{thumb}")).unwrap()).unwrap();
        assert!(served.ends_with("/slides/0001_00-00-00.jpg"), "{served}");
        // … and both addresses of a slide stay what they are, load after load
        let urls = |r: &VideoResult| -> Vec<(String, String)> {
            r.slides
                .iter()
                .map(|s| (s.image_url.clone(), s.thumb_url.clone()))
                .collect()
        };
        let first = urls(&r);
        for _ in 0..3 {
            let again = load_result(&t, "v ü", &tokens).unwrap().unwrap();
            assert_eq!(urls(&again), first);
        }
        // `thumbs` as a link out of the folder: what lies there is never shown
        let outside = f.bin.join("draussen");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("0001_00-00-00.jpg"), "not ours").unwrap();
        std::os::unix::fs::symlink(&outside, &thumbs).unwrap();
        let r = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        let thumb = r.slides[0].thumb_url.rsplit('/').next().unwrap();
        let served = String::from_utf8(tokens.serve(&format!("/{thumb}")).unwrap()).unwrap();
        assert!(served.ends_with("/slides/0001_00-00-00.jpg"), "{served}");
        // `slides` itself as a link: there are no slides of ours
        std::fs::remove_file(&thumbs).unwrap();
        let slides = f.dir("v ü").join("slides");
        let moved = f.bin.join("slides anderswo");
        std::fs::rename(&slides, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &slides).unwrap();
        let r = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        assert!(r.slides.is_empty());
    }

    #[test]
    fn texts_are_named_by_kind_never_by_path() {
        let f = finished();
        let t = f.target.to_string_lossy().into_owned();
        assert_eq!(
            read_artefact(&t, "v ü", ArtefactKind::Summary).unwrap(),
            SUMMARY
        );
        assert!(
            read_artefact(&t, "v ü", ArtefactKind::Notes)
                .unwrap()
                .contains("![1](slides/0001_00-00-00.jpg)")
        );
        assert!(
            read_artefact(&t, "v ü", ArtefactKind::RemakeRequest)
                .unwrap()
                .starts_with("# System")
        );
        let kind: ArtefactKind = serde_json::from_str("\"remakePrompt\"").unwrap();
        assert!(
            read_artefact(&t, "v ü", kind)
                .unwrap()
                .contains("## 7. Abgrenzung")
        );
        assert!(serde_json::from_str::<ArtefactKind>("\"../../etc/passwd\"").is_err());
        for (name, code) in [
            ("../v ü", AppErrorCode::InvalidTargetName),
            ("a/b", AppErrorCode::InvalidTargetName),
            ("nicht da", AppErrorCode::NotFound),
        ] {
            assert_eq!(
                read_artefact(&t, name, ArtefactKind::Summary)
                    .unwrap_err()
                    .code,
                code,
                "{name}"
            );
        }
        assert_eq!(
            read_artefact("relativ", "v ü", ArtefactKind::Summary)
                .unwrap_err()
                .code,
            AppErrorCode::TargetDirMissing
        );
        // a folder that is not ours is not read, even when it has a file of that name
        let foreign = f.dir("fremd");
        std::fs::create_dir(&foreign).unwrap();
        std::fs::write(foreign.join("summary.md"), "privat").unwrap();
        assert_eq!(
            read_artefact(&t, "fremd", ArtefactKind::Summary)
                .unwrap_err()
                .code,
            AppErrorCode::NotFound
        );
        assert_eq!(
            load_result(&t, "fremd", &SlideTokens::default()).unwrap(),
            None
        );
        assert_eq!(
            load_result(&t, "nicht da", &SlideTokens::default()).unwrap(),
            None
        );
        // a text that is missing
        std::fs::remove_file(f.dir("v ü").join("summary.md")).unwrap();
        assert_eq!(
            read_artefact(&t, "v ü", ArtefactKind::Summary)
                .unwrap_err()
                .code,
            AppErrorCode::NotFound
        );
        let r = load_result(&t, "v ü", &SlideTokens::default())
            .unwrap()
            .unwrap();
        assert!(!r.artefacts.contains(&ArtefactKind::Summary));
    }

    #[test]
    fn tokens_of_old_folders_are_forgotten_and_the_folder_to_show() {
        let d = tempfile::tempdir().unwrap();
        let tokens = SlideTokens::default();
        let file = d.path().join("bild.jpg");
        std::fs::write(&file, "x").unwrap();
        let first = tokens.issue(&d.path().join("0"), std::slice::from_ref(&file));
        for i in 1..=MAX_FOLDERS {
            tokens.issue(&d.path().join(i.to_string()), std::slice::from_ref(&file));
        }
        assert_eq!(tokens.serve(&format!("/{}", first[0])), None);
        assert_eq!(tokens.inner.lock().unwrap().by_token.len(), MAX_FOLDERS);
        let t = d.path().to_string_lossy().into_owned();
        // review 001 #4: only a folder of ours is shown – never "some folder with that name"
        let ours = d.path().join("video");
        std::fs::create_dir(&ours).unwrap();
        crate::manifest::save(
            &ours,
            &crate::manifest::Manifest::new("https://a.example/", "0.1.0", "now"),
        )
        .unwrap();
        std::fs::create_dir(d.path().join("Rechner.app")).unwrap();
        assert_eq!(folder_to_show(&t, Some("video")).unwrap(), ours);
        assert_eq!(folder_to_show(&t, Some("Rechner.app")).unwrap(), d.path());
        assert_eq!(folder_to_show(&t, Some("fehlt")).unwrap(), d.path());
        assert_eq!(folder_to_show(&t, Some("../x")).unwrap(), d.path());
        assert_eq!(folder_to_show(&t, None).unwrap(), d.path());
        assert_eq!(
            folder_to_show("/nicht/da", None).unwrap_err().code,
            AppErrorCode::TargetDirMissing
        );
        assert!(is_slide("0001_00-00-00.jpg") && !is_slide("x.jpg"));
    }

    /// Review 001 #2c: a slide that was swapped for a link is not served.
    #[test]
    fn a_slide_that_became_a_link_is_not_served() {
        let f = finished();
        let t = f.target.to_string_lossy().into_owned();
        let tokens = SlideTokens::default();
        let r = load_result(&t, "v ü", &tokens).unwrap().unwrap();
        let token = r.slides[1]
            .image_url
            .rsplit('/')
            .next()
            .unwrap()
            .to_string();
        assert!(tokens.serve(&format!("/{token}")).is_some());
        let slide = f.dir("v ü").join("slides/0002_00-00-03.jpg");
        std::fs::remove_file(&slide).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", &slide).unwrap();
        assert_eq!(tokens.serve(&format!("/{token}")), None);
    }
}
