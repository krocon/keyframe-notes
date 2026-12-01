//! What the user changes in the folder of a video after a run: slides sorted out (and taken
//! back in), texts edited by hand. The window names slides by number and texts by kind –
//! never by path – and everything here only writes into a folder with our manifest.
//!
//! Nothing is deleted: a slide that is sorted out keeps its picture and its entry in
//! `slides.json`, marked `excluded`. A text saved by hand is marked `edited` at its stage, and
//! no run overwrites it (`pipeline.rs`).

use crate::error::{AppError, AppErrorCode};
use crate::fs_atomic::{real_dir_or_absent, write_atomic};
use crate::manifest::{self, Manifest, StageId, StageRecord, StageState};
use crate::pipeline::{self, MAX_TEXT_FILE};
use crate::result::ArtefactKind;
use crate::target;
use crate::text::clean_block;
use crate::time::now_iso;
use std::path::{Path, PathBuf};

/// Slides named in one call.
pub const MAX_NUMBERS: usize = 1000;
/// The provider recorded for an AI text the user wrote or pasted.
pub const MANUAL: &str = "manual";

fn err(code: AppErrorCode, message: &str, path: Option<&Path>) -> AppError {
    AppError::new(code, message, path)
}

/// The folder of a video and its manifest – only when the folder is ours.
fn ours(target_dir: &str, name: &str) -> Result<(PathBuf, Manifest), AppError> {
    let base = Path::new(target_dir);
    if !base.is_absolute() {
        return Err(err(
            AppErrorCode::TargetDirMissing,
            "The target folder is missing",
            None,
        ));
    }
    let dir = target::folder(base, name).ok_or_else(|| {
        err(
            AppErrorCode::InvalidTargetName,
            "The target name is not valid",
            None,
        )
    })?;
    if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return Err(err(
            AppErrorCode::NotFound,
            "No folder of ours with this name",
            Some(&dir),
        ));
    }
    let manifest = manifest::load(&dir)?.ok_or_else(|| {
        err(
            AppErrorCode::NotFound,
            "No folder of ours with this name",
            Some(&dir),
        )
    })?;
    Ok((dir, manifest))
}

fn save(dir: &Path, manifest: &mut Manifest) -> Result<(), AppError> {
    manifest.updated_at = now_iso();
    manifest::save(dir, manifest)
}

/// The stage that makes a text, when the text may be edited by hand.
pub fn stage_of(kind: ArtefactKind) -> Option<StageId> {
    match kind {
        ArtefactKind::Notes => Some(StageId::Notes),
        ArtefactKind::Summary => Some(StageId::Summary),
        ArtefactKind::VisualStyle => Some(StageId::VisualStyle),
        ArtefactKind::RemakePrompt => Some(StageId::RemakePrompt),
        // derived from `transcript.json`, or a request we wrote ourselves
        ArtefactKind::Transcript
        | ArtefactKind::SummaryRequest
        | ArtefactKind::RemakeRequest
        | ArtefactKind::SlideReviewRequest
        | ArtefactKind::VisualStyleRequest => None,
    }
}

/// Whether the text of `stage` was saved by hand.
pub fn is_edited(manifest: &Manifest, stage: StageId) -> bool {
    manifest.stage(stage).extra.get("edited") == Some(&serde_json::Value::Bool(true))
}

/// Writes `notes.md` from the slides that are not sorted out and the transcript.
fn write_notes(dir: &Path, manifest: &Manifest) -> Result<(), AppError> {
    let file = dir.join("notes.md");
    let md = pipeline::notes_of(dir, manifest)?;
    write_atomic(&file, md.as_bytes()).map_err(|e| AppError::from_io(&e, &file))
}

/// Sorts slides out (`excluded = true`) or takes them back in. Every number must be a slide
/// of the folder. The notes follow at once – unless they were edited by hand.
pub fn set_slides_excluded(
    target_dir: &str,
    name: &str,
    numbers: &[usize],
    excluded: bool,
) -> Result<(), AppError> {
    if numbers.is_empty() || numbers.len() > MAX_NUMBERS {
        return Err(err(
            AppErrorCode::TooMany,
            "1 to 1000 slides at a time",
            None,
        ));
    }
    let (dir, mut manifest) = ours(target_dir, name)?;
    if !manifest.is_done(StageId::Slides) {
        return Err(err(AppErrorCode::NotFound, "There are no slides", None));
    }
    let mut slides = pipeline::read_slides(&dir)?;
    if let Some(unknown) = numbers.iter().find(|n| !slides.iter().any(|s| s.n == **n)) {
        return Err(err(
            AppErrorCode::NotFound,
            &format!("There is no slide {unknown}"),
            None,
        ));
    }
    for s in slides.iter_mut().filter(|s| numbers.contains(&s.n)) {
        s.excluded = excluded;
    }
    // everything that can fail by what is in the folder comes first: nothing is marked when
    // the notes that follow cannot be made
    let rewrite = manifest.is_done(StageId::Notes) && !is_edited(&manifest, StageId::Notes);
    let notes = if rewrite {
        Some(pipeline::notes_from(&dir, &manifest, slides.clone())?)
    } else {
        None
    };
    // `slides/` is a folder of ours inside a folder of ours – never a link out of it
    let folder = dir.join("slides");
    real_dir_or_absent(&folder).map_err(|e| AppError::from_io(&e, &folder))?;
    let file = folder.join("slides.json");
    let json = serde_json::to_vec_pretty(&slides)
        .map_err(|e| err(AppErrorCode::Internal, &e.to_string(), None))?;
    write_atomic(&file, &json).map_err(|e| AppError::from_io(&e, &file))?;
    let count = slides.iter().filter(|s| s.excluded).count();
    let record = manifest
        .stage(StageId::Slides)
        .clone()
        .set("excluded", count);
    manifest.set_stage(StageId::Slides, record);
    if let Some(md) = notes {
        let file = dir.join("notes.md");
        write_atomic(&file, md.as_bytes()).map_err(|e| AppError::from_io(&e, &file))?;
    }
    save(&dir, &mut manifest)
}

/// Writes the notes again from the slides and the transcript – also over notes that were
/// edited by hand (the window asks before).
pub fn rewrite_notes(target_dir: &str, name: &str) -> Result<(), AppError> {
    let (dir, mut manifest) = ours(target_dir, name)?;
    if !manifest.is_done(StageId::Slides) {
        return Err(err(AppErrorCode::NotFound, "There are no slides", None));
    }
    write_notes(&dir, &manifest)?;
    let with_transcript = manifest.is_done(StageId::Transcript);
    manifest.set_stage(
        StageId::Notes,
        StageRecord::done(&now_iso()).set("withTranscript", with_transcript),
    );
    save(&dir, &mut manifest)
}

/// Saves a text the user edited (or pasted): the notes, the summary or the remake prompt.
/// The stage is marked `edited` – from now on no run writes this file.
pub fn save_artefact(
    target_dir: &str,
    name: &str,
    kind: ArtefactKind,
    text: &str,
) -> Result<(), AppError> {
    let stage = stage_of(kind).ok_or_else(|| {
        err(
            AppErrorCode::PermissionDenied,
            "This text cannot be edited",
            None,
        )
    })?;
    if text.len() as u64 > MAX_TEXT_FILE {
        return Err(err(AppErrorCode::TooMany, "The text is too long", None));
    }
    let clean = clean_block(text, MAX_TEXT_FILE as usize)
        .ok_or_else(|| err(AppErrorCode::TooMany, "The text is too long", None))?;
    if clean.trim().is_empty() {
        return Err(err(
            AppErrorCode::InvalidSettings,
            "An empty text is not saved",
            None,
        ));
    }
    let (dir, mut manifest) = ours(target_dir, name)?;
    let file = kind.file(&dir);
    let mut record = manifest.stage(stage).clone();
    record.state = StageState::Done;
    record.at = Some(now_iso());
    record.reason = None;
    record.error = None;
    let mut record = record.set("edited", true);
    if stage != StageId::Notes {
        record = record.set("provider", MANUAL);
    }
    manifest.set_stage(stage, record);
    // the mark first: a text that is written but not marked would be lost to the next run
    save(&dir, &mut manifest)?;
    write_atomic(&file, clean.as_bytes()).map_err(|e| AppError::from_io(&e, &file))
}

/// Hands a text the user edited back to the runs: the file stays as it is, the mark goes. The
/// next run decides as for any text (another provider or model writes it again; the notes
/// are written again from the slides).
pub fn release_artefact(target_dir: &str, name: &str, kind: ArtefactKind) -> Result<(), AppError> {
    let stage = stage_of(kind).ok_or_else(|| {
        err(
            AppErrorCode::PermissionDenied,
            "This text cannot be edited",
            None,
        )
    })?;
    let (dir, mut manifest) = ours(target_dir, name)?;
    if !is_edited(&manifest, stage) {
        return Ok(());
    }
    let mut record = manifest.stage(stage).clone();
    record.extra.remove("edited");
    manifest.set_stage(stage, record);
    save(&dir, &mut manifest)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::pipeline::tests::{ANALYSIS, Fixture, SUMMARY, fixed, url_source};
    use crate::pipeline::{Progress, Reporter, run_video};
    use crate::proc::Cancel;

    struct Quiet;
    impl Reporter for Quiet {
        fn stage(&self, _: StageId, _: StageState, _: Option<Progress>, _: Option<&AppError>) {}
        fn video(&self, _: &str, _: f64) {}
    }

    /// A finished folder `v` – with AI texts when `ai` says so.
    fn finished(ai: bool) -> (Fixture, String) {
        let f = Fixture::new();
        let provider = ai.then(|| fixed(vec![Ok(SUMMARY.into()), Ok(ANALYSIS.into())]) as _);
        run(&f, provider);
        let target = f.target.to_string_lossy().into_owned();
        (f, target)
    }

    fn run(f: &Fixture, provider: Option<std::sync::Arc<dyn crate::ai::AiProvider>>) {
        let env = f.env(provider);
        let r = run_video(&env, &f.target, "v", &url_source(), &Cancel::new(), &Quiet);
        assert_eq!(r.unwrap(), None);
    }

    fn read(f: &Fixture, file: &str) -> String {
        std::fs::read_to_string(f.dir("v").join(file)).unwrap()
    }

    #[test]
    fn a_slide_that_is_sorted_out_stays_on_disk_and_leaves_the_notes() {
        let (f, t) = finished(false);
        assert!(read(&f, "notes.md").contains("![2](slides/0002_00-00-03.jpg)"));
        set_slides_excluded(&t, "v", &[2], true).unwrap();
        let slides = pipeline::read_slides(&f.dir("v")).unwrap();
        assert_eq!(
            slides.iter().map(|s| s.excluded).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert!(
            f.dir("v").join("slides/0002_00-00-03.jpg").is_file(),
            "nothing is deleted"
        );
        let json = read(&f, "slides/slides.json");
        assert_eq!(json.matches("\"excluded\": true").count(), 1);
        assert!(
            !json.contains("\"excluded\": false"),
            "only said where it is true"
        );
        // the notes follow at once: the picture is gone, its text goes to the slide before
        let notes = read(&f, "notes.md");
        assert!(!notes.contains("0002_00-00-03.jpg"));
        assert!(notes.contains(
            "![1](slides/0001_00-00-00.jpg)\n\nWillkommen zu diesem Probevideo über Ordner, hier steht die zweite Seite mit ihrem eigenen Text.\n"
        ));
        assert_eq!(f.manifest("v").stage(StageId::Slides).extra["excluded"], 1);
        // taken back in: everything as before
        set_slides_excluded(&t, "v", &[2], false).unwrap();
        assert!(read(&f, "notes.md").contains("![2](slides/0002_00-00-03.jpg)"));
        assert!(!read(&f, "slides/slides.json").contains("excluded"));
        assert_eq!(f.manifest("v").stage(StageId::Slides).extra["excluded"], 0);
        // several at once; a number that is no slide changes nothing
        set_slides_excluded(&t, "v", &[1, 3], true).unwrap();
        let e = set_slides_excluded(&t, "v", &[2, 9], true).unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            (AppErrorCode::NotFound, "There is no slide 9")
        );
        assert_eq!(f.manifest("v").stage(StageId::Slides).extra["excluded"], 2);
        assert_eq!(
            set_slides_excluded(&t, "v", &[], true).unwrap_err().code,
            AppErrorCode::TooMany
        );
        assert_eq!(
            set_slides_excluded(&t, "v", &vec![1; MAX_NUMBERS + 1], true)
                .unwrap_err()
                .code,
            AppErrorCode::TooMany
        );
    }

    #[test]
    fn a_run_keeps_what_was_sorted_out_and_what_was_edited() {
        let (f, t) = finished(false);
        set_slides_excluded(&t, "v", &[3], true).unwrap();
        save_artefact(
            &t,
            "v",
            ArtefactKind::Notes,
            "# Meine Mitschrift\r\n\r\nvon Hand\u{202e}\n",
        )
        .unwrap();
        assert_eq!(read(&f, "notes.md"), "# Meine Mitschrift\n\nvon Hand\n");
        let m = f.manifest("v");
        assert!(is_edited(&m, StageId::Notes));
        assert_eq!(m.stage(StageId::Notes).state, StageState::Done);
        // sorting out more slides leaves notes alone that were edited by hand
        set_slides_excluded(&t, "v", &[2], true).unwrap();
        assert_eq!(read(&f, "notes.md"), "# Meine Mitschrift\n\nvon Hand\n");
        // the answer of another AI, pasted where only the request was
        assert_eq!(
            f.manifest("v").stage(StageId::Summary).state,
            StageState::NeedsAi
        );
        save_artefact(
            &t,
            "v",
            ArtefactKind::Summary,
            "## Kernaussage\n\nVon woanders.\n",
        )
        .unwrap();
        let s = f.manifest("v").stage(StageId::Summary).clone();
        assert_eq!(
            (s.state, &s.extra["provider"], &s.extra["edited"]),
            (StageState::Done, &MANUAL.into(), &true.into())
        );
        // a new run – now with a provider: it writes the remake prompt and leaves the rest
        let provider = fixed(vec![Ok(ANALYSIS.into())]);
        run(&f, Some(provider.clone()));
        assert_eq!(read(&f, "notes.md"), "# Meine Mitschrift\n\nvon Hand\n");
        assert_eq!(read(&f, "summary.md"), "## Kernaussage\n\nVon woanders.\n");
        assert_eq!(
            provider.asked.lock().unwrap().len(),
            1,
            "only the remake prompt was asked for"
        );
        assert_eq!(
            provider.asked.lock().unwrap()[0].images.len(),
            1,
            "only the slide that is left goes to the AI"
        );
        assert!(read(&f, "remake-prompt.md").contains("- Slides: 1\n"));
        let slides = pipeline::read_slides(&f.dir("v")).unwrap();
        assert_eq!(
            slides.iter().filter(|s| s.excluded).count(),
            2,
            "the marks survive the run"
        );
        // "write the notes again" replaces the edited notes – that is what it is for
        rewrite_notes(&t, "v").unwrap();
        let notes = read(&f, "notes.md");
        assert!(notes.starts_with("# Ein Probe-Video | mit Strich\n") && !notes.contains("0002_"));
        assert!(!is_edited(&f.manifest("v"), StageId::Notes));
    }

    #[test]
    fn an_edited_text_can_be_handed_back_to_the_runs() {
        let (f, t) = finished(false);
        save_artefact(&t, "v", ArtefactKind::Summary, "meins\n").unwrap();
        // released: the file stays, the mark goes – and the next run with a provider writes it
        release_artefact(&t, "v", ArtefactKind::Summary).unwrap();
        let m = f.manifest("v");
        assert!(!is_edited(&m, StageId::Summary));
        assert_eq!(read(&f, "summary.md"), "meins\n");
        run(
            &f,
            Some(fixed(vec![Ok(SUMMARY.into()), Ok(ANALYSIS.into())])),
        );
        assert_eq!(read(&f, "summary.md"), SUMMARY);
        // only texts that can be edited can be released; a text that is not edited: nothing
        release_artefact(&t, "v", ArtefactKind::Summary).unwrap();
        assert_eq!(
            release_artefact(&t, "v", ArtefactKind::Transcript)
                .unwrap_err()
                .code,
            AppErrorCode::PermissionDenied
        );
    }

    #[test]
    fn what_cannot_be_finished_is_not_started() {
        let (f, t) = finished(false);
        let before = read(&f, "slides/slides.json");
        // the transcript the notes are made from is broken: nothing is marked
        std::fs::write(f.dir("v").join("transcript.json"), "{").unwrap();
        assert!(set_slides_excluded(&t, "v", &[2], true).is_err());
        assert_eq!(read(&f, "slides/slides.json"), before);
        assert!(
            f.manifest("v")
                .stage(StageId::Slides)
                .extra
                .get("excluded")
                .is_none()
        );
    }

    #[test]
    fn only_three_texts_can_be_saved_and_only_into_a_folder_of_ours() {
        let (f, t) = finished(true);
        for kind in [
            ArtefactKind::Transcript,
            ArtefactKind::SummaryRequest,
            ArtefactKind::RemakeRequest,
        ] {
            assert_eq!(
                save_artefact(&t, "v", kind, "x").unwrap_err().code,
                AppErrorCode::PermissionDenied,
                "{kind:?}"
            );
        }
        let before = read(&f, "remake-prompt.md");
        assert_eq!(
            save_artefact(&t, "v", ArtefactKind::RemakePrompt, "  \n\t")
                .unwrap_err()
                .code,
            AppErrorCode::InvalidSettings
        );
        let big = "x".repeat(MAX_TEXT_FILE as usize + 1);
        assert_eq!(
            save_artefact(&t, "v", ArtefactKind::RemakePrompt, &big)
                .unwrap_err()
                .code,
            AppErrorCode::TooMany
        );
        assert_eq!(read(&f, "remake-prompt.md"), before);
        // a folder that is not ours, a name that is no folder name, a relative target
        std::fs::create_dir(f.dir("fremd")).unwrap();
        for (target, name, code) in [
            (t.as_str(), "fremd", AppErrorCode::NotFound),
            (t.as_str(), "gibt es nicht", AppErrorCode::NotFound),
            (t.as_str(), "../v", AppErrorCode::InvalidTargetName),
            ("relativ", "v", AppErrorCode::TargetDirMissing),
        ] {
            assert_eq!(
                save_artefact(target, name, ArtefactKind::Summary, "x")
                    .unwrap_err()
                    .code,
                code,
                "{name}"
            );
            assert_eq!(
                set_slides_excluded(target, name, &[1], true)
                    .unwrap_err()
                    .code,
                code
            );
            assert_eq!(rewrite_notes(target, name).unwrap_err().code, code);
        }
        assert_eq!(std::fs::read_dir(f.dir("fremd")).unwrap().count(), 0);
        // a link planted where the text goes is replaced, not written through
        let victim = f.bin.join("victim");
        std::fs::write(&victim, "mine").unwrap();
        std::fs::remove_file(f.dir("v").join("summary.md")).unwrap();
        std::os::unix::fs::symlink(&victim, f.dir("v").join("summary.md")).unwrap();
        save_artefact(&t, "v", ArtefactKind::Summary, "neu").unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "mine");
        assert_eq!(read(&f, "summary.md"), "neu");
        // `slides/` as a link out of the folder: nothing is written there
        let (g, t) = finished(false);
        let outside = g.bin.join("draussen");
        std::fs::rename(g.dir("v").join("slides"), &outside).unwrap();
        std::os::unix::fs::symlink(&outside, g.dir("v").join("slides")).unwrap();
        assert!(set_slides_excluded(&t, "v", &[1], true).is_err());
        assert!(
            !std::fs::read_to_string(outside.join("slides.json"))
                .unwrap()
                .contains("excluded")
        );
    }
}
