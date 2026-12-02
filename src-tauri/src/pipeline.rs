//! The pipeline of one video: probe → download → transcript → slides → notes → summary →
//! remake prompt. Every stage writes into a temp file (or `.tmp/`) and renames, records its
//! result in the manifest and is **skipped on the next start when its artefact is done**.
//! A stage that fails does not stop the stages that do not need it.
//!
//! Everything here works inside `TARGET/<target name>/`; the folder is ours only with a
//! manifest for the same URL ([`crate::target::target_state`]). File names are fixed – never
//! a title from the network.

use crate::ai::AiProvider;
use crate::ai::request::{self, OutLang, VideoFacts};
use crate::error::{AppError, AppErrorCode};
use crate::ffmpeg;
use crate::ffprobe;
use crate::fs_atomic::{is_plain_file, real_dir_or_absent, write_atomic};
use crate::manifest::{self, Manifest, StageId, StageRecord, StageState, ToolVersions};
use crate::notes::{self, Numbers};
use crate::platform::files::{Copied, copy_new};
use crate::proc::{self, Cancel, Lines, Run};
use crate::settings::AiLanguage;
use crate::slides::{self, Detector, SlideInfo, SlideParams};
use crate::sources::{self, Source};
use crate::target::{self, TargetReason, TargetState};
use crate::text::new_marker;
use crate::time::now_iso;
use crate::transcript::{SourceKind, Transcript, TranscriptJson, track, vtt, whisper};
use crate::ytdlp::{self, Line, Programs};
use serde::Serialize;
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PROBE_TIMEOUT: Duration = Duration::from_secs(180);
pub const FRAME_TIMEOUT: Duration = Duration::from_secs(120);
pub const MAX_TEXT_FILE: u64 = 4 * 1024 * 1024;
/// `transcript.json` with the time of every word is larger than subtitles.
pub const MAX_TRANSCRIPT_FILE: u64 = whisper::MAX_JSON_BYTES;
const MAX_AI_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
/// A preview is a JPEG with an edge of [`THUMB_EDGE`] – some ten kilobytes. A file under its
/// name that is larger than this is not one of ours, and it is not sent to anybody.
const MAX_THUMB_BYTES: u64 = 512 * 1024;
/// All previews of one review together (before base64).
const MAX_REVIEW_BYTES: u64 = 16 * 1024 * 1024;
/// The long edge of a preview picture (`slides/thumbs/`): what tables and grids show.
pub const THUMB_EDGE: u32 = 480;
const AI_IMAGE_EDGE: u32 = 1568;
const TMP: &str = ".tmp";

/// The local speech recogniser: the program that was found and the model the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whisper {
    pub program: PathBuf,
    pub model: PathBuf,
}

/// What the rows of a job need – so a job of files only starts without yt-dlp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    pub yt_dlp: bool,
}

/// Everything a run needs that does not come from the window: found and read by Rust.
pub struct Env {
    pub programs: Programs,
    /// `None`: not set up – a video without subtitles has no transcript.
    pub whisper: Option<Whisper>,
    pub child_env: Vec<(String, String)>,
    pub app_version: String,
    pub tool_versions: ToolVersions,
    pub max_height: u32,
    pub slides: SlideParams,
    pub ai_language: AiLanguage,
    pub ai_images: bool,
    pub ai_model: String,
    /// `None` = provider `off`: only the request files are written.
    pub provider: Option<Arc<dyn AiProvider>>,
    pub production_rules: String,
}

/// Keep in sync with `Progress` in `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// 0–1, `None` = unknown.
    pub fraction: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_done: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_bps: Option<u64>,
}

impl Progress {
    pub fn fraction(done: f64, total: f64) -> Progress {
        Progress {
            fraction: (total > 0.0 && done.is_finite()).then(|| (done / total).clamp(0.0, 1.0)),
            ..Progress::default()
        }
    }
}

/// Where a run reports to.
pub trait Reporter {
    fn stage(
        &self,
        stage: StageId,
        state: StageState,
        progress: Option<Progress>,
        error: Option<&AppError>,
    );
    /// What the probe found out.
    fn video(&self, title: &str, duration_seconds: f64);
}

/// What the probe tells about a video.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProbeInfo {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub duration: f64,
    pub language: Option<String>,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub subs: Vec<String>,
    pub auto: Vec<String>,
}

/// The programs of a run from what the search found. Without ffmpeg nothing starts, without
/// yt-dlp only a job that needs none (video files of this machine); a JavaScript runtime is
/// passed on only when it is usable. ffprobe is the one next to ffmpeg.
pub fn programs_from(
    report: &crate::tools::ToolsReport,
    needs: Needs,
) -> Result<(Programs, ToolVersions), AppError> {
    use crate::tools::{ToolState, ToolStatus};
    let need = |t: &ToolStatus, name: &str| -> Result<PathBuf, AppError> {
        match (&t.path, t.state) {
            (Some(p), ToolState::Ok) => Ok(PathBuf::from(p)),
            _ => Err(AppError::new(
                AppErrorCode::ToolMissing,
                format!("{name} was not found"),
                None,
            )),
        }
    };
    let yt_dlp = match need(&report.yt_dlp, "yt-dlp") {
        Ok(p) => p,
        Err(e) if needs.yt_dlp => return Err(e),
        // no row asks for it: a row that would, fails with "the program could not be started"
        Err(_) => PathBuf::new(),
    };
    let ffmpeg = need(&report.ffmpeg, "ffmpeg")?;
    let ffprobe = ffprobe::program_next_to(&ffmpeg);
    let js = &report.js_runtime;
    let js_runtime = match (&js.path, &js.name, js.state) {
        (Some(p), Some(n), ToolState::Ok) => Some((n.clone(), PathBuf::from(p))),
        _ => None,
    };
    let versions = ToolVersions {
        yt_dlp: report.yt_dlp.version.clone().unwrap_or_default(),
        ffmpeg: report.ffmpeg.version.clone().unwrap_or_default(),
        js_runtime: match (&js_runtime, &js.version) {
            (Some((n, _)), Some(v)) => format!("{n} {v}"),
            _ => String::new(),
        },
        whisper: String::new(),
    };
    Ok((
        Programs {
            yt_dlp,
            ffmpeg,
            ffprobe,
            js_runtime,
            // the choice of the job, set when it starts (`jobs::run_job`)
            cookies_browser: None,
        },
        versions,
    ))
}

/// The speech recogniser of a run: the program that was found and answers, and the model
/// path of the settings. `None` when one of the two is missing – then nothing is recognised.
/// Whether the model file is there is checked when it is needed.
pub fn whisper_from(report: &crate::tools::ToolsReport, model_path: &str) -> Option<Whisper> {
    use crate::tools::ToolState;
    let t = &report.whisper;
    match (&t.path, t.state) {
        (Some(p), ToolState::Ok) if !model_path.is_empty() => Some(Whisper {
            program: PathBuf::from(p),
            model: PathBuf::from(model_path),
        }),
        _ => None,
    }
}

/// Size and time of the last change (seconds since 1970) of a source file.
fn file_identity(file: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(file).ok()?;
    let modified = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((m.len(), modified))
}

/// Whether the file a folder was made from is still the file at its path. `true` when the
/// folder does not say (nothing was probed yet).
fn same_file(manifest: &Manifest, file: &Path) -> bool {
    let probe = manifest.stage(StageId::Probe);
    if probe.state != StageState::Done {
        return true;
    }
    let recorded = (
        probe.extra.get("size").and_then(Value::as_u64),
        probe.extra.get("modified").and_then(Value::as_u64),
    );
    match (recorded, file_identity(file)) {
        ((Some(size), Some(modified)), Some(now)) => (size, modified) == now,
        _ => true,
    }
}

fn failed(code: AppErrorCode, message: impl Into<String>, path: Option<&Path>) -> AppError {
    AppError::new(code, message, path)
}

/// yt-dlp ended with an error: `code` – unless its last line asks for a sign-in, which the
/// user can answer by naming a browser to read the cookies from, or says that the cookies of
/// that browser could not be read.
fn ytdlp_failed(code: AppErrorCode, stderr: &str) -> AppError {
    let text = ytdlp::error_text(stderr);
    let code = if ytdlp::cookies_unreadable(&text) {
        AppErrorCode::CookiesUnreadable
    } else if ytdlp::asks_for_sign_in(&text) {
        AppErrorCode::SignInRequired
    } else {
        code
    };
    failed(code, text, None)
}

fn io(e: &std::io::Error, path: &Path) -> AppError {
    AppError::from_io(e, path)
}

/// Runs yt-dlp without downloading and reads what it says about `url`.
pub fn probe(env: &Env, cwd: &Path, url: &str, cancel: &Cancel) -> Result<ProbeInfo, AppError> {
    let marker = new_marker();
    let args = ytdlp::probe_args(&env.programs, &marker, url);
    let mut info = ProbeInfo::default();
    let mut lines = Lines::new(ytdlp::MAX_LINE);
    let mut take = |line: &str| match ytdlp::parse_line(&marker, line) {
        Some(Line::Id(v)) => info.id = v,
        Some(Line::Title(v)) => info.title = v,
        Some(Line::Channel(v)) => info.channel = v,
        Some(Line::Duration(v)) => info.duration = v,
        Some(Line::Language(v)) => info.language = v,
        Some(Line::Width(v)) => info.width = v,
        Some(Line::Height(v)) => info.height = v,
        Some(Line::Fps(v)) => info.fps = v,
        Some(Line::Subs(v)) => info.subs = v,
        Some(Line::Auto(v)) => info.auto = v,
        _ => {}
    };
    let done = proc::run(
        &Run {
            program: &env.programs.yt_dlp,
            args: &args,
            cwd,
            env: &env.child_env,
            stdin: None,
            timeout: Some(PROBE_TIMEOUT),
        },
        cancel,
        &mut |bytes| lines.push(bytes, &mut take),
    )?;
    lines.finish(&mut take);
    if !done.success || info.id.is_empty() {
        return Err(ytdlp_failed(AppErrorCode::DownloadFailed, &done.stderr));
    }
    Ok(info)
}

fn read_text(file: &Path, max: u64) -> Result<Option<Vec<u8>>, AppError> {
    match std::fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(&e, file)),
        // a link or a pipe with this name is never opened
        Ok(m) if !m.is_file() => {
            return Err(failed(AppErrorCode::Io, "Not a plain file", Some(file)));
        }
        Ok(_) => {}
    }
    let f = match std::fs::File::open(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(&e, file)),
        Ok(f) => f,
    };
    let mut bytes = Vec::new();
    f.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| io(&e, file))?;
    if bytes.len() as u64 > max {
        return Err(failed(
            AppErrorCode::TooMany,
            "The file is too large",
            Some(file),
        ));
    }
    Ok(Some(bytes))
}

fn write(file: &Path, bytes: &[u8]) -> Result<(), AppError> {
    write_atomic(file, bytes).map_err(|e| io(&e, file))
}

/// A slide file as we name it (`0001_00-00-42.jpg`) – what `slides.json` may point to.
pub fn valid_slide_file(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 17
        && name.ends_with(".jpg")
        && b[4] == b'_'
        && b[7] == b'-'
        && b[10] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13..) || c.is_ascii_digit())
}

/// `slides/slides.json` of a video folder; entries that do not look like ours are dropped.
pub fn read_slides(dir: &Path) -> Result<Vec<SlideInfo>, AppError> {
    // a folder of ours inside a folder of ours – what lies behind a link is not read
    let folder = dir.join("slides");
    real_dir_or_absent(&folder).map_err(|e| io(&e, &folder))?;
    let file = folder.join("slides.json");
    let Some(bytes) = read_text(&file, MAX_TEXT_FILE)? else {
        return Ok(Vec::new());
    };
    let all: Vec<SlideInfo> = serde_json::from_slice(&bytes).map_err(|_| {
        failed(
            AppErrorCode::SlidesFailed,
            "slides.json is broken",
            Some(&file),
        )
    })?;
    // a number names one slide: a second entry with it is dropped
    let mut numbers = std::collections::HashSet::new();
    Ok(all
        .into_iter()
        .filter(|s| valid_slide_file(&s.file) && s.time.is_finite() && s.stand_seconds.is_finite())
        .filter(|s| numbers.insert(s.n))
        .take(1000)
        .collect())
}

/// The slides that are not sorted out – what notes, numbers and AI requests are made from.
pub fn included(slides: Vec<SlideInfo>) -> Vec<SlideInfo> {
    slides.into_iter().filter(|s| !s.excluded).collect()
}

/// `notes.md` of a folder as it would be written now: the slides that are not sorted out and
/// the transcript, when there is one.
pub fn notes_of(dir: &Path, manifest: &Manifest) -> Result<String, AppError> {
    notes_from(dir, manifest, read_slides(dir)?)
}

/// `notes.md` for `slides` (all of them – the ones that are sorted out are left out here).
pub fn notes_from(
    dir: &Path,
    manifest: &Manifest,
    slides: Vec<SlideInfo>,
) -> Result<String, AppError> {
    let slides = included(slides);
    let transcript = if manifest.is_done(StageId::Transcript) {
        read_transcript(dir)?
    } else {
        None
    };
    Ok(notes::notes_markdown(
        &manifest.video.title,
        &slides,
        transcript.as_ref(),
    ))
}

/// `transcript.json` of a video folder.
pub fn read_transcript(dir: &Path) -> Result<Option<Transcript>, AppError> {
    let file = dir.join("transcript.json");
    let Some(bytes) = read_text(&file, MAX_TRANSCRIPT_FILE)? else {
        return Ok(None);
    };
    let json: TranscriptJson = serde_json::from_slice(&bytes).map_err(|_| {
        failed(
            AppErrorCode::SubtitlesFailed,
            "transcript.json is broken",
            Some(&file),
        )
    })?;
    Ok(Some(Transcript::from_json(json)))
}

/// The numbers of a video from what is in its folder.
pub fn numbers_of(m: &Manifest, transcript: Option<&Transcript>, slides: &[SlideInfo]) -> Numbers {
    notes::numbers(
        m.video.duration_seconds,
        m.video.language.as_deref(),
        (m.video.width, m.video.height),
        transcript,
        slides,
    )
}

/// The slides whose pictures go to an AI that describes how the video looks: the key slides
/// of the review (`slideReview`) when there are any, else slides spread over the video –
/// and no speaker picture as long as there is anything else. At most `count`, in their order.
/// `slides` are the slides that are not sorted out.
pub fn picture_slides(slides: &[SlideInfo], count: usize) -> Vec<SlideInfo> {
    let not_speaker = |s: &&SlideInfo| s.kind != Some(slides::SlideKind::Speaker);
    let keys: Vec<&SlideInfo> = slides
        .iter()
        .filter(|s| s.key)
        .filter(not_speaker)
        .collect();
    let pages: Vec<&SlideInfo> = slides.iter().filter(not_speaker).collect();
    let pool = if !keys.is_empty() {
        keys
    } else if !pages.is_empty() {
        pages
    } else {
        slides.iter().collect()
    };
    spread(pool.len(), count)
        .into_iter()
        .map(|i| pool[i].clone())
        .collect()
}

/// Up to `count` indices spread evenly over `0..len`.
pub fn spread(len: usize, count: usize) -> Vec<usize> {
    if len == 0 || count == 0 {
        return Vec::new();
    }
    if len <= count {
        return (0..len).collect();
    }
    if count == 1 {
        return vec![len / 2];
    }
    (0..count).map(|i| i * (len - 1) / (count - 1)).collect()
}

struct Work<'a> {
    env: &'a Env,
    dir: PathBuf,
    /// The URL for yt-dlp; for a file of this machine its `file://` address (never run).
    url: String,
    /// The video file the user picked, when the source is one.
    file: Option<PathBuf>,
    cancel: &'a Cancel,
    reporter: &'a dyn Reporter,
    manifest: Manifest,
    first_error: Option<AppError>,
}

enum StageResult {
    /// The stage ended: this goes into the manifest.
    Record(StageRecord),
    /// The artefact is there already.
    Kept,
}

impl Work<'_> {
    fn run_program(
        &self,
        program: &Path,
        args: &[String],
        timeout: Option<Duration>,
        on_stdout: &mut dyn FnMut(&[u8]),
    ) -> Result<proc::Finished, AppError> {
        proc::run(
            &Run {
                program,
                args,
                cwd: &self.dir,
                env: &self.env.child_env,
                stdin: None,
                timeout,
            },
            self.cancel,
            on_stdout,
        )
    }

    fn save(&mut self) -> Result<(), AppError> {
        self.manifest.updated_at = now_iso();
        manifest::save(&self.dir, &self.manifest)
    }

    fn progress(&self, stage: StageId, progress: Progress) {
        self.reporter
            .stage(stage, StageState::Running, Some(progress), None);
    }

    /// Runs one stage: reports, records, saves. A failure is recorded and remembered – only
    /// a cancel (or a manifest that cannot be written) ends the run.
    fn stage(
        &mut self,
        id: StageId,
        body: impl FnOnce(&mut Self) -> Result<StageResult, AppError>,
    ) -> Result<(), AppError> {
        self.cancel.check()?;
        self.reporter.stage(id, StageState::Running, None, None);
        match body(self) {
            Ok(StageResult::Kept) => {
                self.reporter
                    .stage(id, self.manifest.stage(id).state, None, None);
                Ok(())
            }
            Ok(StageResult::Record(record)) => {
                let state = record.state;
                self.manifest.set_stage(id, record);
                self.save()?;
                self.reporter.stage(id, state, None, None);
                Ok(())
            }
            Err(e) if e.code == AppErrorCode::Cancelled => Err(e),
            Err(e) => {
                self.manifest
                    .set_stage(id, StageRecord::failed(&now_iso(), e.code));
                self.save()?;
                self.reporter.stage(id, StageState::Failed, None, Some(&e));
                self.first_error.get_or_insert(e);
                Ok(())
            }
        }
    }

    fn skipped(reason: &str) -> Result<StageResult, AppError> {
        Ok(StageResult::Record(StageRecord::with(
            StageState::Skipped,
            &now_iso(),
            Some(reason),
        )))
    }

    fn video_file(&self) -> Option<String> {
        self.manifest
            .video
            .file
            .clone()
            .filter(|f| ffmpeg::valid_video_file(f) && is_plain_file(&self.dir.join(f)))
    }

    // ---- probe ----

    /// A fresh folder below `.tmp/` (relative name and path): made now under a random name,
    /// so nobody can have put a link where a program is about to write.
    fn fresh_work_dir(&self) -> Result<(String, PathBuf), AppError> {
        let tmp = self.dir.join(TMP);
        real_dir_or_absent(&tmp).map_err(|e| io(&e, &tmp))?;
        std::fs::create_dir_all(&tmp).map_err(|e| io(&e, &tmp))?;
        let work = whisper::new_work_dir();
        let work_dir = self.dir.join(&work);
        std::fs::create_dir(&work_dir).map_err(|e| io(&e, &work_dir))?;
        Ok((work, work_dir))
    }

    /// What ffprobe says about the video file the user picked.
    fn probe_file(&mut self, file: &Path) -> Result<StageResult, AppError> {
        if self.manifest.is_done(StageId::Probe) {
            self.reporter.video(
                &self.manifest.video.title,
                self.manifest.video.duration_seconds,
            );
            return Ok(StageResult::Kept);
        }
        let no_video = |message: String| failed(AppErrorCode::DownloadFailed, message, Some(file));
        let Some(program) = self.env.programs.ffprobe.clone() else {
            return Err(failed(
                AppErrorCode::ToolMissing,
                "ffprobe was not found next to ffmpeg",
                None,
            ));
        };
        let args =
            ffprobe::args(file).ok_or_else(|| no_video("The path is not absolute".into()))?;
        let mut out: Vec<u8> = Vec::new();
        let done = self.run_program(&program, &args, Some(PROBE_TIMEOUT), &mut |bytes| {
            // one byte more than allowed is enough to know it is too much
            let room = (ffprobe::MAX_OUTPUT + 1).saturating_sub(out.len());
            out.extend_from_slice(&bytes[..bytes.len().min(room)]);
        })?;
        if !done.success {
            return Err(no_video(ytdlp::error_text(&done.stderr)));
        }
        let facts = ffprobe::parse(&out)
            .map_err(|e| no_video(format!("The file is no video we can read: {e:?}")))?;
        let title = sources::title_of(file);
        self.reporter.video(&title, facts.duration);
        let v = &mut self.manifest.video;
        v.title = title;
        v.channel = String::new();
        v.duration_seconds = facts.duration;
        // what the container says about the language is not to be trusted; the recogniser
        // finds it out
        v.language = None;
        v.width = facts.width;
        v.height = facts.height;
        v.fps = facts.fps;
        let (size, modified) = file_identity(file).unwrap_or_default();
        Ok(StageResult::Record(
            StageRecord::done(&now_iso())
                .set("local", true)
                .set("audio", facts.audio)
                // which file this was: the same path may hold another video tomorrow
                .set("size", size)
                .set("modified", modified),
        ))
    }

    /// The video file the user picked becomes `video.<ext>` of the folder: a clone where the
    /// file system can (no time, no space), else a copy – through a fresh temp folder, so
    /// there is never half a video under its final name. The source is only read.
    fn import_file(&mut self, file: &Path) -> Result<StageResult, AppError> {
        if !self.manifest.is_done(StageId::Probe) {
            return Self::skipped("no_probe");
        }
        if self.manifest.is_done(StageId::Download) && self.video_file().is_some() {
            return Ok(StageResult::Kept);
        }
        let ext = sources::extension(file).ok_or_else(|| {
            failed(
                AppErrorCode::DownloadFailed,
                "This is no video file",
                Some(file),
            )
        })?;
        let name = format!("video.{ext}");
        self.remove_foreign_names()?;
        // a video of an earlier, unfinished copy
        let target = self.dir.join(&name);
        match std::fs::remove_file(&target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(&e, &target)),
            _ => {}
        }
        let (_, work_dir) = self.fresh_work_dir()?;
        let tmp = work_dir.join(&name);
        self.progress(StageId::Download, Progress::default());
        let reporter = self.reporter;
        let cancel = self.cancel;
        let mut last = Instant::now() - Duration::from_secs(1);
        let copied = copy_new(
            file,
            &tmp,
            &mut |done, total| {
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    let mut p = Progress::fraction(done as f64, total as f64);
                    p.bytes_done = Some(done);
                    p.bytes_total = (total > 0).then_some(total);
                    reporter.stage(StageId::Download, StageState::Running, Some(p), None);
                }
            },
            &|| !cancel.is_cancelled(),
        );
        let result = match copied {
            Ok((how, bytes)) => std::fs::rename(&tmp, &target)
                .map(|()| (how, bytes))
                .map_err(|e| io(&e, &target)),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => Err(proc::cancelled()),
            // reading or writing failed – which side, the message says
            Err(e) => Err(failed(
                AppErrorCode::DownloadFailed,
                format!("The video could not be copied: {e}"),
                None,
            )),
        };
        let _ = std::fs::remove_dir_all(&work_dir);
        let (how, bytes) = result?;
        self.manifest.video.file = Some(name);
        Ok(StageResult::Record(
            StageRecord::done(&now_iso())
                .set(
                    "copied",
                    match how {
                        Copied::Clone => "clone",
                        Copied::Copy => "copy",
                    },
                )
                .set("bytes", bytes),
        ))
    }

    fn probe(&mut self) -> Result<StageResult, AppError> {
        if let Some(file) = self.file.clone() {
            return self.probe_file(&file);
        }
        if self.manifest.is_done(StageId::Probe) && !self.manifest.source.video_id.is_empty() {
            self.reporter.video(
                &self.manifest.video.title,
                self.manifest.video.duration_seconds,
            );
            return Ok(StageResult::Kept);
        }
        let info = probe(self.env, &self.dir, &self.url, self.cancel)?;
        self.reporter.video(&info.title, info.duration);
        self.manifest.source.video_id = info.id;
        let v = &mut self.manifest.video;
        v.title = info.title;
        v.channel = info.channel;
        v.duration_seconds = info.duration;
        v.language = info.language;
        v.width = info.width;
        v.height = info.height;
        v.fps = info.fps;
        Ok(StageResult::Record(
            StageRecord::done(&now_iso())
                .set("subtitles", json!(info.subs))
                .set("automaticCaptions", json!(info.auto)),
        ))
    }

    // ---- download ----

    fn download(&mut self) -> Result<StageResult, AppError> {
        if let Some(file) = self.file.clone() {
            return self.import_file(&file);
        }
        if !self.manifest.is_done(StageId::Probe) {
            return Self::skipped("no_probe");
        }
        if self.manifest.is_done(StageId::Download) && self.video_file().is_some() {
            return Ok(StageResult::Kept);
        }
        self.remove_foreign_names()?;
        let marker = new_marker();
        let args =
            ytdlp::download_args(&self.env.programs, &marker, self.env.max_height, &self.url);
        let mut reported: Option<String> = None;
        let mut lines = Lines::new(ytdlp::MAX_LINE);
        let mut last = Instant::now() - Duration::from_secs(1);
        let reporter = self.reporter;
        let mut take = |line: &str| match ytdlp::parse_line(&marker, line) {
            Some(Line::Download { done, total, rate }) => {
                if last.elapsed() >= Duration::from_millis(250) {
                    last = Instant::now();
                    let mut p = Progress::fraction(done as f64, total as f64);
                    p.bytes_done = Some(done);
                    p.bytes_total = (total > 0).then_some(total);
                    p.rate_bps = (rate > 0).then_some(rate);
                    reporter.stage(StageId::Download, StageState::Running, Some(p), None);
                }
            }
            Some(Line::Post) => {
                reporter.stage(
                    StageId::Download,
                    StageState::Running,
                    Some(Progress::default()),
                    None,
                );
            }
            Some(Line::File(path)) => reported = Some(path),
            _ => {}
        };
        let done = self.run_program(&self.env.programs.yt_dlp, &args, None, &mut |b| {
            lines.push(b, &mut take)
        })?;
        lines.finish(&mut take);
        if !done.success {
            return Err(ytdlp_failed(AppErrorCode::DownloadFailed, &done.stderr));
        }
        // only a file of ours in our folder counts – whatever the program printed
        let name = reported
            .as_deref()
            .and_then(|p| Path::new(p).file_name())
            .and_then(|n| n.to_str())
            .filter(|n| ffmpeg::valid_video_file(n) && is_plain_file(&self.dir.join(n)))
            .map(str::to_string)
            .or_else(|| self.find_video());
        let Some(name) = name else {
            return Err(failed(
                AppErrorCode::DownloadFailed,
                "yt-dlp reported no video file",
                None,
            ));
        };
        self.manifest.video.file = Some(name);
        Ok(StageResult::Record(
            StageRecord::done(&now_iso()).set("maxHeight", self.env.max_height),
        ))
    }

    /// A link (or anything else that is no plain file) under a name a download writes to is
    /// unlinked first – the program would write through it.
    fn remove_foreign_names(&self) -> Result<(), AppError> {
        let entries = std::fs::read_dir(&self.dir).map_err(|e| io(&e, &self.dir))?;
        for e in entries.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            let ours = name.starts_with("video.") || name.starts_with("subtitles.");
            if ours && !e.file_type().is_ok_and(|t| t.is_file()) {
                let path = e.path();
                // `remove_file` unlinks a link; a folder with such a name is not ours to clear
                std::fs::remove_file(&path).map_err(|e| io(&e, &path))?;
            }
        }
        Ok(())
    }

    /// The one `video.<ext>` in the folder.
    fn find_video(&self) -> Option<String> {
        let mut found: Vec<String> = std::fs::read_dir(&self.dir)
            .ok()?
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| ffmpeg::valid_video_file(n))
            .collect();
        (found.len() == 1).then(|| found.remove(0))
    }

    // ---- transcript ----

    fn missing(reason: &str) -> Result<StageResult, AppError> {
        Ok(StageResult::Record(StageRecord::with(
            StageState::Missing,
            &now_iso(),
            Some(reason),
        )))
    }

    /// The transcript: YouTube's subtitles first; when there are none (or they cannot be
    /// loaded) and a speech recogniser is set up, the sound of the video.
    fn transcript(&mut self) -> Result<StageResult, AppError> {
        if !self.manifest.is_done(StageId::Probe) {
            return Self::skipped("no_probe");
        }
        if self.manifest.is_done(StageId::Transcript)
            && is_plain_file(&self.dir.join("transcript.json"))
        {
            return Ok(StageResult::Kept);
        }
        // the recogniser found nothing to recognise last time, and nothing changed since: the
        // video is not listened to again (minutes of work for the same answer)
        let heard = self.env.whisper.as_ref().map(|w| {
            (
                whisper::model_name(&w.model),
                self.env.tool_versions.whisper.clone(),
            )
        });
        let rec = self.manifest.stage(StageId::Transcript);
        if rec.state == StageState::Missing
            && matches!(rec.reason.as_deref(), Some("no_speech" | "no_audio"))
            && let Some((model, version)) = &heard
            && rec.extra.get("model").and_then(Value::as_str) == Some(model)
            && rec.extra.get("whisper").and_then(Value::as_str) == Some(version)
        {
            return Ok(StageResult::Kept);
        }
        // ffprobe found no sound track: there is nothing to listen to
        if self.silent() && self.env.whisper.is_some() {
            return Self::missing("no_audio");
        }
        let mut model = None;
        let t = match self.youtube_transcript() {
            Ok(Some(t)) => t,
            Err(e) if e.code == AppErrorCode::Cancelled => return Err(e),
            youtube => match (self.env.whisper.clone(), youtube) {
                (Some(w), youtube) => match self.whisper_transcript(&w)? {
                    Ok(t) => {
                        model = Some(whisper::model_name(&w.model));
                        t
                    }
                    Err(reason) => {
                        // subtitles exist but could not be loaded: that stays the news
                        youtube?;
                        let (model, version) = heard.unwrap_or_default();
                        return Ok(StageResult::Record(
                            StageRecord::with(StageState::Missing, &now_iso(), Some(reason))
                                .set("model", model)
                                .set("whisper", version),
                        ));
                    }
                },
                (None, Err(e)) => return Err(e),
                (None, Ok(_)) if self.silent() => return Self::missing("no_audio"),
                // a file of this machine has no subtitles to ask for
                (None, Ok(_)) if self.file.is_some() => {
                    return Self::missing("no_subtitles_local");
                }
                (None, Ok(_)) => return Self::missing("no_subtitles"),
            },
        };
        let json = serde_json::to_vec_pretty(&t.to_json())
            .map_err(|e| failed(AppErrorCode::Internal, e.to_string(), None))?;
        if json.len() as u64 > MAX_TRANSCRIPT_FILE {
            // it could be written, but never read again
            return Err(failed(
                AppErrorCode::TranscribeFailed,
                "The transcript is too large",
                None,
            ));
        }
        write(&self.dir.join("transcript.json"), &json)?;
        write(
            &self.dir.join("transcript.md"),
            t.to_markdown(&self.manifest.video.title).as_bytes(),
        )?;
        let mut record = StageRecord::done(&now_iso())
            .set("source", json!(t.source))
            .set("track", t.track.clone())
            .set("segments", t.segments.len())
            .set("words", t.words());
        if let Some(model) = model {
            record = record.set("model", model);
        }
        Ok(StageResult::Record(record))
    }

    /// A video file of this machine without a sound track (as ffprobe saw it).
    fn silent(&self) -> bool {
        self.file.is_some()
            && self.manifest.stage(StageId::Probe).extra.get("audio") == Some(&Value::Bool(false))
    }

    /// The subtitles YouTube has in the language of the video. `Ok(None)`: there are none.
    fn youtube_transcript(&mut self) -> Result<Option<Transcript>, AppError> {
        if self.file.is_some() {
            return Ok(None);
        }
        let list = |key: &str| -> Vec<String> {
            self.manifest
                .stage(StageId::Probe)
                .extra
                .get(key)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        let chosen = track::choose(
            self.manifest.video.language.as_deref(),
            &list("subtitles"),
            &list("automaticCaptions"),
        );
        let Some(chosen) = chosen else {
            return Ok(None);
        };
        self.remove_foreign_names()?;
        let args =
            ytdlp::subtitle_args(&self.env.programs, &chosen, &self.url).ok_or_else(|| {
                failed(
                    AppErrorCode::SubtitlesFailed,
                    "The track name is not valid",
                    None,
                )
            })?;
        let done = self.run_program(
            &self.env.programs.yt_dlp,
            &args,
            Some(PROBE_TIMEOUT),
            &mut |_| {},
        )?;
        if !done.success {
            return Err(ytdlp_failed(AppErrorCode::SubtitlesFailed, &done.stderr));
        }
        let file_name = ytdlp::subtitle_file(&chosen.name).ok_or_else(|| {
            failed(
                AppErrorCode::SubtitlesFailed,
                "The track name is not valid",
                None,
            )
        })?;
        let file = self.dir.join(&file_name);
        let bytes = read_text(&file, vtt::MAX_BYTES as u64)
            .map_err(|e| failed(AppErrorCode::SubtitlesFailed, e.message, Some(&file)))?
            .ok_or_else(|| {
                failed(
                    AppErrorCode::SubtitlesFailed,
                    "yt-dlp wrote no subtitle file",
                    None,
                )
            })?;
        let segments = vtt::parse(&bytes).map_err(|e| {
            failed(
                AppErrorCode::SubtitlesFailed,
                format!("The subtitles cannot be read: {e:?}"),
                Some(&file),
            )
        })?;
        if segments.is_empty() {
            return Ok(None);
        }
        Ok(Some(Transcript {
            source: chosen.kind,
            track: chosen.name.clone(),
            segments,
        }))
    }

    /// Recognises the speech of the video on this machine: ffmpeg writes the sound as WAV
    /// into a fresh folder below `.tmp/`, `whisper-cli` writes its words as JSON next to it.
    /// `Ok(Err(reason))`: there is nothing to recognise.
    fn whisper_transcript(
        &mut self,
        w: &Whisper,
    ) -> Result<Result<Transcript, &'static str>, AppError> {
        let Some(video) = self.video_file() else {
            return Ok(Err("no_video"));
        };
        if !whisper::valid_model(&w.model) {
            return Err(failed(
                AppErrorCode::TranscribeFailed,
                "The model file is missing",
                Some(&w.model),
            ));
        }
        // a folder nobody else can have put anything into: the programs write with plain
        // "open and truncate" – through any link they find
        let (work, work_dir) = self.fresh_work_dir()?;
        let result = self.recognise(w, &video, &work);
        // the sound of an hour is a hundred megabytes: gone before the slides start
        let _ = std::fs::remove_dir_all(&work_dir);
        result
    }

    fn recognise(
        &mut self,
        w: &Whisper,
        video: &str,
        work: &str,
    ) -> Result<Result<Transcript, &'static str>, AppError> {
        let wrong = |message: String, path: Option<&Path>| {
            failed(AppErrorCode::TranscribeFailed, message, path)
        };
        self.progress(StageId::Transcript, Progress::default());
        // 1. the sound, in the one form every build of the program reads
        let audio = whisper::audio_file(work);
        let done = self.run_program(
            &self.env.programs.ffmpeg,
            &ffmpeg::audio_args(video, &audio),
            None,
            &mut |_| {},
        )?;
        if !done.success {
            // "Stream map '0:a:0' matches no streams": the video has no sound track
            if done.stderr.contains("matches no streams") {
                return Ok(Err("no_audio"));
            }
            return Err(wrong(ytdlp::error_text(&done.stderr), None));
        }
        if !is_plain_file(&self.dir.join(&audio)) {
            return Err(wrong("ffmpeg wrote no sound file".into(), None));
        }
        // 2. the words. A language the program does not know ends without a result and with
        // exit code 0: then it finds the language out itself
        let asked = whisper::language_arg(self.manifest.video.language.as_deref());
        let mut languages = vec![asked];
        if languages[0] != "auto" {
            languages.push("auto".into());
        }
        let out = self.dir.join(whisper::output_file(work));
        let duration = self.manifest.video.duration_seconds;
        let mut recognised = None;
        let mut said = String::new();
        for language in &languages {
            match std::fs::remove_file(&out) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io(&e, &out)),
                _ => {}
            }
            let args = whisper::args(&w.model, language, work)
                .ok_or_else(|| wrong("The model path is not absolute".into(), Some(&w.model)))?;
            let reporter = self.reporter;
            let mut lines = Lines::new(whisper::MAX_LINE);
            let mut last = Instant::now() - Duration::from_secs(1);
            let mut take = |line: &str| {
                if let Some(at) = whisper::progress_seconds(line)
                    && last.elapsed() >= Duration::from_millis(250)
                {
                    last = Instant::now();
                    let p = Progress::fraction(at, duration);
                    reporter.stage(StageId::Transcript, StageState::Running, Some(p), None);
                }
            };
            let done =
                self.run_program(&w.program, &args, None, &mut |b| lines.push(b, &mut take))?;
            said = whisper::error_text(&done.stderr);
            if !done.success {
                // it failed (no model, a crash after twenty minutes): not asked a second time
                break;
            }
            // exit code 0 proves nothing (an unknown argument ends with 0): the file does
            if let Some(bytes) = read_text(&out, whisper::MAX_JSON_BYTES)
                .map_err(|e| wrong(e.message, Some(&out)))?
            {
                recognised = Some(
                    whisper::parse(&bytes)
                        .map_err(|e| wrong(format!("The result cannot be read: {e:?}"), None))?,
                );
                break;
            }
        }
        let Some(recognised) = recognised else {
            return Err(wrong(
                if said.is_empty() {
                    "whisper-cli wrote no result".into()
                } else {
                    said
                },
                None,
            ));
        };
        self.cancel.check()?;
        if recognised.words.is_empty() {
            return Ok(Err("no_speech"));
        }
        let track = recognised
            .language
            .clone()
            .unwrap_or_else(|| languages[0].clone());
        if self.manifest.video.language.is_none() {
            self.manifest.video.language = recognised.language;
        }
        Ok(Ok(Transcript {
            source: SourceKind::Whisper,
            track,
            segments: whisper::segments(recognised.words),
        }))
    }

    // ---- slides ----

    fn slides(&mut self) -> Result<StageResult, AppError> {
        let Some(video) = self.video_file() else {
            return Self::skipped("no_video");
        };
        let params = json!(self.env.slides);
        if self.manifest.is_done(StageId::Slides)
            && self.manifest.stage(StageId::Slides).extra.get("params") == Some(&params)
            && is_plain_file(&self.dir.join("slides").join("slides.json"))
        {
            // a folder of an earlier version has no preview pictures yet: they are made now.
            // A failure there is no reason to detect the slides again
            match self.missing_thumbs() {
                Err(e) if e.code == AppErrorCode::Cancelled => return Err(e),
                _ => return Ok(StageResult::Kept),
            }
        }
        // 1. look at the whole video in small grey frames
        let expected = self.manifest.video.duration_seconds * f64::from(slides::SAMPLE_FPS);
        let mut detector = Detector::new(&self.env.slides);
        let mut pending: Vec<u8> = Vec::with_capacity(2 * slides::FRAME_BYTES);
        let reporter = self.reporter;
        let args = ffmpeg::analysis_args(&video);
        let done = self.run_program(&self.env.programs.ffmpeg, &args, None, &mut |bytes| {
            pending.extend_from_slice(bytes);
            let mut used = 0;
            while pending.len() - used >= slides::FRAME_BYTES {
                detector.push(&pending[used..used + slides::FRAME_BYTES]);
                used += slides::FRAME_BYTES;
                if detector.frames().is_multiple_of(40) {
                    // the analysis is the first three quarters of the stage
                    let mut p = Progress::fraction(detector.frames() as f64, expected);
                    p.fraction = p.fraction.map(|f| f * 0.75);
                    reporter.stage(StageId::Slides, StageState::Running, Some(p), None);
                }
            }
            pending.drain(..used);
        })?;
        if !done.success {
            return Err(failed(
                AppErrorCode::SlidesFailed,
                ytdlp::error_text(&done.stderr),
                None,
            ));
        }
        let frames = detector.frames();
        let picks = slides::select(&detector.finish(), &self.env.slides);
        let infos = slides::slide_infos(&picks);
        // 2. fetch the pictures in full size – and a small one of each – into a fresh folder
        let (work, work_dir) = self.fresh_work_dir()?;
        let result = self.write_slides(&video, &infos, &work, &work_dir);
        let _ = std::fs::remove_dir_all(&work_dir);
        result?;
        Ok(StageResult::Record(
            StageRecord::done(&now_iso())
                .set("count", infos.len())
                .set("frames", frames)
                // names this detection: what is made from the slides remembers it
                .set("id", new_marker())
                .set("thumbs", true)
                .set("params", params),
        ))
    }

    /// The pictures of the slides, their previews and `slides.json` in `work`; then the
    /// finished folder replaces `slides/` in one step.
    fn write_slides(
        &mut self,
        video: &str,
        infos: &[SlideInfo],
        work: &str,
        work_dir: &Path,
    ) -> Result<(), AppError> {
        let tmp = work_dir.join("slides");
        std::fs::create_dir(&tmp).map_err(|e| io(&e, &tmp))?;
        std::fs::create_dir(tmp.join("thumbs")).map_err(|e| io(&e, &tmp))?;
        for (i, s) in infos.iter().enumerate() {
            let out = format!("{work}/slides/{}", s.file);
            let args = ffmpeg::frame_args(video, s.pick_time, &out);
            let done = self.run_program(
                &self.env.programs.ffmpeg,
                &args,
                Some(FRAME_TIMEOUT),
                &mut |_| {},
            )?;
            if !done.success || !is_plain_file(&tmp.join(&s.file)) {
                return Err(failed(
                    AppErrorCode::SlidesFailed,
                    ytdlp::error_text(&done.stderr),
                    None,
                ));
            }
            self.thumb(&out, &format!("{work}/slides/thumbs/{}", s.file))?;
            let mut p = Progress::fraction((i + 1) as f64, infos.len() as f64);
            p.fraction = p.fraction.map(|f| 0.75 + f * 0.25);
            self.progress(StageId::Slides, p);
        }
        let json = serde_json::to_vec_pretty(&infos)
            .map_err(|e| failed(AppErrorCode::Internal, e.to_string(), None))?;
        write(&tmp.join("slides.json"), &json)?;
        // the finished folder replaces the old one in one step
        self.cancel.check()?;
        let target = self.dir.join("slides");
        match std::fs::symlink_metadata(&target) {
            Ok(m) if m.is_dir() => std::fs::remove_dir_all(&target).map_err(|e| io(&e, &target))?,
            Ok(_) => std::fs::remove_file(&target).map_err(|e| io(&e, &target))?,
            Err(_) => {}
        }
        std::fs::rename(&tmp, &target).map_err(|e| io(&e, &target))
    }

    /// One preview picture: `picture` scaled down into `out` (both relative to the folder).
    fn thumb(&self, picture: &str, out: &str) -> Result<(), AppError> {
        let done = self.run_program(
            &self.env.programs.ffmpeg,
            &ffmpeg::scaled_args(picture, THUMB_EDGE, out),
            Some(FRAME_TIMEOUT),
            &mut |_| {},
        )?;
        if !done.success || !is_plain_file(&self.dir.join(out)) {
            return Err(failed(
                AppErrorCode::SlidesFailed,
                ytdlp::error_text(&done.stderr),
                None,
            ));
        }
        Ok(())
    }

    /// Makes the preview pictures that are missing (a folder written before there were any).
    fn missing_thumbs(&mut self) -> Result<(), AppError> {
        let folder = self.dir.join("slides");
        let thumbs = folder.join("thumbs");
        let slides = read_slides(&self.dir)?;
        let missing: Vec<&SlideInfo> = slides
            .iter()
            .filter(|s| !is_plain_file(&thumbs.join(&s.file)))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        // both are folders of ours inside a folder of ours – never links out of it
        real_dir_or_absent(&folder).map_err(|e| io(&e, &folder))?;
        real_dir_or_absent(&thumbs).map_err(|e| io(&e, &thumbs))?;
        let (work, work_dir) = self.fresh_work_dir()?;
        let result = (|| {
            for s in &missing {
                if !is_plain_file(&folder.join(&s.file)) {
                    continue;
                }
                // one picture that cannot be scaled does not keep the others away
                match self.thumb(&format!("slides/{}", s.file), &format!("{work}/{}", s.file)) {
                    Err(e) if e.code == AppErrorCode::Cancelled => return Err(e),
                    _ => {}
                }
            }
            std::fs::create_dir_all(&thumbs).map_err(|e| io(&e, &thumbs))?;
            for s in &missing {
                let (from, to) = (work_dir.join(&s.file), thumbs.join(&s.file));
                if is_plain_file(&from) {
                    // a link or a folder under the name of a preview is replaced, not followed
                    match std::fs::symlink_metadata(&to) {
                        Ok(m) if m.is_dir() => continue,
                        Ok(_) => std::fs::remove_file(&to).map_err(|e| io(&e, &to))?,
                        Err(_) => {}
                    }
                    std::fs::rename(&from, &to).map_err(|e| io(&e, &to))?;
                }
            }
            Ok(())
        })();
        let _ = std::fs::remove_dir_all(&work_dir);
        result
    }

    // ---- notes ----

    fn notes(&mut self) -> Result<StageResult, AppError> {
        // notes the user edited by hand are theirs: no run writes over them – and a run in
        // which the slides fail does not take their mark away
        if crate::edit::is_edited(&self.manifest, StageId::Notes)
            && is_plain_file(&self.dir.join("notes.md"))
        {
            return Ok(StageResult::Kept);
        }
        if !self.manifest.is_done(StageId::Slides) {
            return Self::skipped("no_slides");
        }
        let md = notes_of(&self.dir, &self.manifest)?;
        write(&self.dir.join("notes.md"), md.as_bytes())?;
        Ok(StageResult::Record(StageRecord::done(&now_iso()).set(
            "withTranscript",
            self.manifest.is_done(StageId::Transcript),
        )))
    }

    fn transcript_if_done(&self) -> Result<Option<Transcript>, AppError> {
        if self.manifest.is_done(StageId::Transcript) {
            read_transcript(&self.dir)
        } else {
            Ok(None)
        }
    }

    // ---- AI ----

    /// The slides `chosen`, scaled down for an AI, as `ai/<prefix>-NN.jpg` – and their bytes.
    /// The pictures of an earlier request with this prefix are removed first.
    fn ai_images(
        &self,
        chosen: &[SlideInfo],
        prefix: &str,
    ) -> Result<(Vec<String>, Vec<Vec<u8>>), AppError> {
        let ai = self.dir.join("ai");
        real_dir_or_absent(&ai).map_err(|e| io(&e, &ai))?;
        // the pictures are read from a folder of ours – never from behind a link
        let slides = self.dir.join("slides");
        real_dir_or_absent(&slides).map_err(|e| io(&e, &slides))?;
        if let Ok(entries) = std::fs::read_dir(&ai) {
            for e in entries.filter_map(Result::ok) {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with(&format!("{prefix}-")) && name.ends_with(".jpg") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let (work, work_dir) = self.fresh_work_dir()?;
        let result = (|| {
            let (mut names, mut images) = (Vec::new(), Vec::new());
            for (n, slide) in chosen.iter().enumerate() {
                let source = self.dir.join("slides").join(&slide.file);
                if !is_plain_file(&source) {
                    return Err(failed(
                        AppErrorCode::SlidesFailed,
                        "A slide is no plain file",
                        Some(&source),
                    ));
                }
                let name = format!("{prefix}-{:02}.jpg", n + 1);
                let out = format!("{work}/{name}");
                let args =
                    ffmpeg::scaled_args(&format!("slides/{}", slide.file), AI_IMAGE_EDGE, &out);
                let done = self.run_program(
                    &self.env.programs.ffmpeg,
                    &args,
                    Some(FRAME_TIMEOUT),
                    &mut |_| {},
                )?;
                let bytes = if done.success {
                    read_text(&self.dir.join(&out), MAX_AI_IMAGE_BYTES)?
                } else {
                    None
                };
                let Some(bytes) = bytes else {
                    return Err(failed(
                        AppErrorCode::SlidesFailed,
                        ytdlp::error_text(&done.stderr),
                        None,
                    ));
                };
                write(&ai.join(&name), &bytes)?;
                names.push(format!("ai/{name}"));
                images.push(bytes);
            }
            Ok((names, images))
        })();
        let _ = std::fs::remove_dir_all(&work_dir);
        result
    }

    /// Whether the text of an AI stage is there: the stage is done and its file is a file.
    fn ai_text_there(&self, id: StageId, file: &str) -> bool {
        self.manifest.stage(id).state == StageState::Done && is_plain_file(&self.dir.join(file))
    }

    /// Whether what stage `id` has was made by the provider and the model of this run – or
    /// there is no provider now (switching the AI off throws nothing away).
    fn same_provider(&self, id: StageId) -> bool {
        let rec = self.manifest.stage(id);
        self.env.provider.as_ref().is_none_or(|p| {
            rec.extra.get("provider").and_then(Value::as_str) == Some(p.id())
                && rec.extra.get("model").and_then(Value::as_str)
                    == Some(self.env.ai_model.as_str())
        })
    }

    /// Whether the text of an AI stage is there and still the one this run would ask for.
    fn ai_text_kept(&self, id: StageId, file: &str) -> bool {
        self.ai_text_there(id, file) && self.same_provider(id)
    }

    /// The name of the detection the slides come from: a random mark of the stage `slides`
    /// (its time for a folder written before there was one – a time alone can repeat).
    fn slides_id(&self) -> Option<String> {
        let rec = self.manifest.stage(StageId::Slides);
        rec.extra
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| rec.at.clone())
    }

    /// What a text that is written from the pictures of the slides is made from now.
    /// `shown`: the slides whose pictures would be sent – none when no picture can be.
    fn pictures(&self, all: &[SlideInfo], shown: Option<&[SlideInfo]>) -> Pictures {
        Pictures {
            slides_id: self.slides_id(),
            excluded: all.iter().filter(|s| s.excluded).map(|s| s.n).collect(),
            shown: shown.map(|slides| slides.iter().map(|s| s.n).collect()),
        }
    }

    /// Whether the text of `id` was made from what it would be made from `now`: the same
    /// detection of the slides, the same slides sorted out, the same pictures shown. What a
    /// record does not say (a folder of an older version) is not called old on a guess, and
    /// neither are pictures that cannot be sent now.
    fn same_pictures(&self, id: StageId, now: &Pictures) -> bool {
        let extra = &self.manifest.stage(id).extra;
        let same = |key: &str, now: Option<Value>| match (extra.get(key), now) {
            (Some(then), Some(now)) => *then == now,
            _ => true,
        };
        same("slidesId", now.slides_id.as_ref().map(|id| json!(id)))
            && same("excluded", Some(json!(now.excluded)))
            && same("shown", now.shown.as_ref().map(|shown| json!(shown)))
    }

    /// Why a stage that needs pictures cannot run, if it cannot.
    fn no_pictures(&self) -> Option<&'static str> {
        if !self.manifest.is_done(StageId::Slides) {
            return Some("no_slides");
        }
        if !self.env.ai_images {
            return Some("images_off");
        }
        if self
            .env
            .provider
            .as_ref()
            .is_some_and(|p| !p.takes_images())
        {
            return Some("no_images");
        }
        None
    }

    /// An AI looks at every slide (as a small picture): what it is, and which pages show best
    /// how the video is made. The answer is written into `slides.json` – nothing is sorted
    /// out by it.
    fn slide_review(&mut self) -> Result<StageResult, AppError> {
        let slides_id = self.slides_id();
        let rec = self.manifest.stage(StageId::SlideReview);
        let blocked = self.no_pictures();
        // a review belongs to one detection of the slides. One that is there stays when
        // nobody could make it again: switching the AI or the pictures off throws nothing away
        let of_these_slides = self.manifest.is_done(StageId::Slides)
            && rec.extra.get("slidesId").and_then(Value::as_str) == slides_id.as_deref();
        if rec.state == StageState::Done
            && of_these_slides
            && (blocked.is_some() || self.same_provider(StageId::SlideReview))
        {
            return Ok(StageResult::Kept);
        }
        if let Some(reason) = blocked {
            return Self::skipped(reason);
        }
        // the answer is JSON for `slides.json` – nothing a user could paste into the window.
        // Without a provider this stage waits for nobody, and nothing is read for it
        let Some(provider) = self.env.provider.clone() else {
            return Self::skipped("no_provider");
        };
        // both are folders of ours: what lies behind a link is not read – and never sent
        let folder = self.dir.join("slides");
        let thumbs = folder.join("thumbs");
        real_dir_or_absent(&folder).map_err(|e| io(&e, &folder))?;
        real_dir_or_absent(&thumbs).map_err(|e| io(&e, &thumbs))?;
        let mut all = read_slides(&self.dir)?;
        // what goes to the AI: the small picture of every slide that is not sorted out
        let size = |s: &SlideInfo| {
            std::fs::symlink_metadata(thumbs.join(&s.file))
                .ok()
                .filter(|m| m.is_file() && m.len() <= MAX_THUMB_BYTES)
                .map(|m| m.len())
        };
        let with_preview: Vec<(&SlideInfo, u64)> = all
            .iter()
            .filter(|s| !s.excluded)
            .filter_map(|s| size(s).map(|bytes| (s, bytes)))
            .collect();
        if with_preview.is_empty() {
            return Self::skipped("no_slides");
        }
        let count = with_preview.len();
        // as many as one request takes, spread over the video – fewer when they are large
        let mut take = request::MAX_REVIEW_IMAGES;
        let chosen = loop {
            let chosen: Vec<&SlideInfo> = spread(count, take)
                .into_iter()
                .map(|i| with_preview[i].0)
                .collect();
            let bytes: u64 = spread(count, take)
                .into_iter()
                .map(|i| with_preview[i].1)
                .sum();
            if bytes <= MAX_REVIEW_BYTES || take <= 1 {
                break chosen;
            }
            take = take * 3 / 4;
        };
        let mut numbers = Vec::with_capacity(chosen.len());
        let mut images = Vec::with_capacity(chosen.len());
        let mut names = Vec::with_capacity(chosen.len());
        for s in &chosen {
            let file = thumbs.join(&s.file);
            let bytes = read_text(&file, MAX_THUMB_BYTES)?
                .ok_or_else(|| failed(AppErrorCode::SlidesFailed, "A preview is missing", None))?;
            numbers.push(s.n);
            images.push(bytes);
            names.push(format!("slides/thumbs/{}", s.file));
        }
        let req = request::review_request(&numbers, images);
        let ai_dir = self.dir.join("ai");
        real_dir_or_absent(&ai_dir).map_err(|e| io(&e, &ai_dir))?;
        write(
            &ai_dir.join("slide-review.request.md"),
            request::request_markdown(&req, &names).as_bytes(),
        )?;
        let answer = provider.complete(&req, self.cancel)?;
        self.cancel.check()?;
        let reviewed = request::parse_review(&answer, &numbers)?;
        // an older review is replaced as a whole
        for s in &mut all {
            let r = reviewed.iter().find(|r| r.n == s.n);
            s.kind = r.map(|r| r.kind);
            s.key = r.is_some_and(|r| r.key);
        }
        let json = serde_json::to_vec_pretty(&all)
            .map_err(|e| failed(AppErrorCode::Internal, e.to_string(), None))?;
        write(&folder.join("slides.json"), &json)?;
        let speakers = all
            .iter()
            .filter(|s| s.kind == Some(slides::SlideKind::Speaker))
            .count();
        let mut record = StageRecord::done(&now_iso())
            .set("provider", provider.id())
            .set("model", self.env.ai_model.clone())
            .set("count", count)
            .set("reviewed", numbers.len())
            .set("judged", reviewed.len())
            .set("key", all.iter().filter(|s| s.key).count())
            .set("speakers", speakers);
        if let Some(id) = slides_id {
            record = record.set("slidesId", id);
        }
        Ok(StageResult::Record(record))
    }

    /// An AI describes the visual style of the video from a few of its slides
    /// (`visual-style.md`). No transcript is needed.
    fn visual_style(&mut self) -> Result<StageResult, AppError> {
        const FILE: &str = "visual-style.md";
        // a text the user wrote, pasted or edited is theirs
        if crate::edit::is_edited(&self.manifest, StageId::VisualStyle)
            && is_plain_file(&self.dir.join(FILE))
        {
            return Ok(StageResult::Kept);
        }
        // a text that is there stays when nobody could write it again (no slides, pictures
        // off, a provider that takes none, no provider): nothing is thrown away by a setting
        let there = self.ai_text_there(StageId::VisualStyle, FILE);
        let blocked = self.no_pictures();
        if there && (blocked.is_some() || self.env.provider.is_none()) {
            return Ok(StageResult::Kept);
        }
        if let Some(reason) = blocked {
            return Self::skipped(reason);
        }
        let all = read_slides(&self.dir)?;
        let slides = included(all.clone());
        let chosen = picture_slides(&slides, request::MAX_IMAGES);
        if chosen.is_empty() {
            return if there {
                Ok(StageResult::Kept)
            } else {
                Self::skipped("no_slides")
            };
        }
        let now = self.pictures(&all, Some(&chosen));
        let same = self.same_pictures(StageId::VisualStyle, &now);
        if same && self.ai_text_kept(StageId::VisualStyle, FILE) {
            return Ok(StageResult::Kept);
        }
        // no provider, and the request with its pictures lies there already
        let request_file = self.dir.join("ai").join("visual-style.request.md");
        if same
            && self.env.provider.is_none()
            && self.manifest.stage(StageId::VisualStyle).state == StageState::NeedsAi
            && is_plain_file(&request_file)
        {
            return Ok(StageResult::Kept);
        }
        let transcript = self.transcript_if_done()?;
        let numbers = numbers_of(&self.manifest, transcript.as_ref(), &slides);
        let lang = request::out_lang(
            self.env.ai_language,
            self.manifest.video.language.as_deref(),
        );
        let (names, images) = self.ai_images(&chosen, "style")?;
        let shown: Vec<usize> = chosen.iter().map(|s| s.n).collect();
        let req = request::style_request(&numbers, &shown, images, lang);
        write(
            &request_file,
            request::request_markdown(&req, &names).as_bytes(),
        )?;
        let Some(provider) = self.env.provider.clone() else {
            return Ok(StageResult::Record(now.on(
                StageRecord::with(StageState::NeedsAi, &now_iso(), None).set("provider", "off"),
            )));
        };
        let answer = provider.complete(&req, self.cancel)?;
        self.cancel.check()?;
        let answer = request::clean_answer(&answer)?;
        if !request::has_style_sections(&answer, lang) {
            return Err(failed(
                AppErrorCode::AiFailed,
                "The answer does not have the sections asked for",
                None,
            ));
        }
        write(
            &self.dir.join(FILE),
            request::from_first_style_section(&answer, lang).as_bytes(),
        )?;
        Ok(StageResult::Record(
            now.on(StageRecord::done(&now_iso())
                .set("provider", provider.id())
                .set("model", self.env.ai_model.clone())
                .set("language", if lang == OutLang::De { "de" } else { "en" })
                .set("images", names.len())),
        ))
    }

    fn ai(&mut self, id: StageId) -> Result<StageResult, AppError> {
        // a text the user wrote, pasted or edited is theirs – whatever provider is set now,
        // and also when there is no transcript an AI could have written it from
        let own = if id == StageId::RemakePrompt {
            "remake-prompt.md"
        } else {
            "summary.md"
        };
        if crate::edit::is_edited(&self.manifest, id) && is_plain_file(&self.dir.join(own)) {
            return Ok(StageResult::Kept);
        }
        let Some(transcript) = self.transcript_if_done()? else {
            return Self::skipped("no_transcript");
        };
        let remake = id == StageId::RemakePrompt;
        let (request_file, answer_file) = if remake {
            ("remake.request.md", "remake-prompt.md")
        } else {
            ("summary.request.md", "summary.md")
        };
        // only the slides that were not sorted out count, and only they are shown to an AI
        let all = if self.manifest.is_done(StageId::Slides) {
            read_slides(&self.dir)?
        } else {
            Vec::new()
        };
        let slides = included(all.clone());
        let numbers = numbers_of(&self.manifest, Some(&transcript), &slides);
        let lang = request::out_lang(
            self.env.ai_language,
            self.manifest.video.language.as_deref(),
        );
        let provider = self.env.provider.clone();
        let provider_id = provider.as_ref().map_or("off", |p| p.id());
        let with_images = remake
            && self.env.ai_images
            && !slides.is_empty()
            && provider.as_ref().is_some_and(|p| p.takes_images());
        // the key slides of the review, else slides spread over the video
        let chosen = if with_images {
            picture_slides(&slides, request::MAX_IMAGES)
        } else {
            Vec::new()
        };
        let now = self.pictures(&all, with_images.then_some(&chosen[..]));
        if self.ai_text_kept(id, answer_file) {
            // the remake prompt counts the slides and is written from their pictures: one that
            // was made from other slides or other pictures is old (reviews 004 #2, 005 #4) –
            // but only somebody who can show the pictures again writes over one that was made
            // from pictures (review 005 #1)
            let made_from_pictures = self
                .manifest
                .stage(id)
                .extra
                .get("images")
                .and_then(Value::as_u64)
                .is_some_and(|n| n > 0);
            if !remake
                || provider.is_none()
                || (made_from_pictures && !with_images)
                || self.same_pictures(id, &now)
            {
                return Ok(StageResult::Kept);
            }
        }
        let ai_dir = self.dir.join("ai");
        real_dir_or_absent(&ai_dir).map_err(|e| io(&e, &ai_dir))?;
        let facts = VideoFacts {
            title: &self.manifest.video.title,
            channel: &self.manifest.video.channel,
            numbers: &numbers,
        };
        let lines = transcript.timed_lines();
        let marker = new_marker();
        let (image_names, images) = if with_images {
            self.ai_images(&chosen, "slide")?
        } else {
            (Vec::new(), Vec::new())
        };
        let req = if remake {
            request::remake_request(&facts, &lines, lang, &marker, images)?
        } else {
            request::summary_request(&facts, &lines, lang, &marker)?
        };
        write(
            &self.dir.join("ai").join(request_file),
            request::request_markdown(&req, &image_names).as_bytes(),
        )?;
        let Some(provider) = provider else {
            return Ok(StageResult::Record(
                StageRecord::with(StageState::NeedsAi, &now_iso(), None)
                    .set("provider", provider_id),
            ));
        };
        let answer = provider.complete(&req, self.cancel)?;
        self.cancel.check()?;
        let answer = request::clean_answer(&answer)?;
        let text = if remake {
            if !request::has_sections(&answer, lang, with_images) {
                return Err(failed(
                    AppErrorCode::AiFailed,
                    "The answer does not have the sections asked for",
                    None,
                ));
            }
            let spoken: String = transcript
                .segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if request::copies_original(&spoken, &answer) {
                return Err(failed(
                    AppErrorCode::AiFailed,
                    "The answer repeats sentences of the video",
                    None,
                ));
            }
            request::remake_prompt(
                &numbers,
                lang,
                request::from_first_section(&answer, lang),
                with_images,
                &self.env.production_rules,
            )
        } else {
            answer
        };
        write(&self.dir.join(answer_file), text.as_bytes())?;
        let record = StageRecord::done(&now_iso())
            .set("provider", provider_id)
            .set("model", self.env.ai_model.clone())
            .set("language", if lang == OutLang::De { "de" } else { "en" })
            .set("images", image_names.len());
        // only the remake prompt is made from the slides
        Ok(StageResult::Record(if remake {
            now.on(record)
        } else {
            record
        }))
    }
}

/// What a text written from the pictures of the slides was made from – kept in the record of
/// its stage, so that a later run can tell whether the text is old.
struct Pictures {
    /// Which detection of the slides ([`Work::slides_id`]).
    slides_id: Option<String>,
    /// The numbers of the slides that are sorted out.
    excluded: Vec<usize>,
    /// The numbers of the slides whose pictures are shown; none when no picture can be sent.
    shown: Option<Vec<usize>>,
}

impl Pictures {
    fn on(&self, mut record: StageRecord) -> StageRecord {
        if let Some(id) = &self.slides_id {
            record = record.set("slidesId", id.clone());
        }
        record
            .set("excluded", json!(self.excluded))
            .set("shown", json!(self.shown.clone().unwrap_or_default()))
    }
}

fn target_error(reason: TargetReason, dir: &Path) -> AppError {
    let (code, text) = match reason {
        TargetReason::Name(_) => (
            AppErrorCode::InvalidTargetName,
            "The target name is not valid",
        ),
        TargetReason::Duplicate => (
            AppErrorCode::DuplicateTargetName,
            "The target name is used twice",
        ),
        TargetReason::Exists => (
            AppErrorCode::TargetExists,
            "The folder exists and is not ours",
        ),
        TargetReason::Manifest => (
            AppErrorCode::ManifestInvalid,
            "The manifest in the folder cannot be read",
        ),
        TargetReason::DirMissing => (
            AppErrorCode::TargetDirMissing,
            "The target folder is missing",
        ),
    };
    AppError::new(code, text, Some(dir))
}

/// Runs all stages for one video. `source` is the checked source of the row (a normalised
/// URL, or a file the user picked), `name` the target name.
/// `Ok(None)`: everything that could run did. `Ok(Some(error))`: a stage failed (the first
/// error). `Err`: cancelled, or the folder cannot be used.
pub fn run_video(
    env: &Env,
    target_dir: &Path,
    name: &str,
    source: &Source,
    cancel: &Cancel,
    reporter: &dyn Reporter,
) -> Result<Option<AppError>, AppError> {
    cancel.check()?;
    let url = source.url();
    let dir = target::folder(target_dir, name).ok_or_else(|| {
        AppError::new(
            AppErrorCode::InvalidTargetName,
            "The target name is not valid",
            None,
        )
    })?;
    if !target_dir.is_absolute() || !target_dir.is_dir() {
        return Err(target_error(TargetReason::DirMissing, target_dir));
    }
    let now = now_iso();
    let mut manifest = match target::target_state(&dir, url).map_err(|r| target_error(r, &dir))? {
        TargetState::New => {
            // `create_dir`, not `create_dir_all`: nobody else may have made it meanwhile
            std::fs::create_dir(&dir).map_err(|e| io(&e, &dir))?;
            Manifest::new(url, &env.app_version, &now)
        }
        _ => manifest::load(&dir)?
            // read again: it must still be the folder for this URL
            .filter(|m| m.source.url == url)
            .ok_or_else(|| target_error(TargetReason::Exists, &dir))?,
    };
    // the same path, but another video (exported again, replaced): the folder holds the
    // slides and texts of the old one – it is left as it is
    if let Some(file) = source.file()
        && !same_file(&manifest, file)
    {
        return Err(AppError::new(
            AppErrorCode::TargetExists,
            "The video file changed since this folder was made",
            Some(file),
        ));
    }
    manifest.app = env.app_version.clone();
    manifest.tools = env.tool_versions.clone();
    let _ = std::fs::remove_dir_all(dir.join(TMP));
    let mut w = Work {
        env,
        dir,
        url: url.to_string(),
        file: source.file().map(Path::to_path_buf),
        cancel,
        reporter,
        manifest,
        first_error: None,
    };
    w.save()?;
    let result = (|| {
        w.stage(StageId::Probe, Work::probe)?;
        w.stage(StageId::Download, Work::download)?;
        w.stage(StageId::Transcript, Work::transcript)?;
        w.stage(StageId::Slides, Work::slides)?;
        w.stage(StageId::Notes, Work::notes)?;
        w.stage(StageId::SlideReview, Work::slide_review)?;
        w.stage(StageId::Summary, |w| w.ai(StageId::Summary))?;
        w.stage(StageId::VisualStyle, Work::visual_style)?;
        w.stage(StageId::RemakePrompt, |w| w.ai(StageId::RemakePrompt))
    })();
    let _ = std::fs::remove_dir_all(w.dir.join(TMP));
    result.map(|()| w.first_error)
}

#[cfg(test)]
#[path = "pipeline_tests.rs"]
pub(crate) mod tests;
