//! Long work is a job: one at a time, on its own thread, with events for the window and a
//! cancel token. Two kinds: `process` runs the pipeline for every row of the list, one video
//! after the other; `suggestNames` asks yt-dlp for the titles and proposes target names.
//! Both go to the network – and only start because the user pressed a button.

use crate::error::{AppError, AppErrorCode};
use crate::manifest::{StageId, StageState};
use crate::pipeline::{self, Env, Needs, Progress, Reporter};
use crate::proc::Cancel;
use crate::sources::{self, PickedFiles};
use crate::target::{self, RowInput, TargetReason};
use crate::urls::{self, MAX_URLS};
use crate::ytdlp::Browser;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const MAX_ID_CHARS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UrlRow {
    pub id: String,
    pub url: String,
}

/// What the window asks for. Keep in sync with `JobSpec` in
/// `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum JobSpec {
    SuggestNames {
        rows: Vec<UrlRow>,
        /// The browser yt-dlp reads the cookies from – one of the names of `Browser`.
        #[serde(default)]
        cookies_browser: Option<Browser>,
    },
    Process {
        target_dir: String,
        rows: Vec<RowInput>,
        #[serde(default)]
        cookies_browser: Option<Browser>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobEnd {
    Done,
    /// At least one row (or one stage of a row) failed.
    DoneWithErrors,
    Cancelled,
    /// The job could not run at all (a program is missing …).
    Failed,
}

/// Keep in sync with `JobEvent` in `src/app/core/jobs/jobs.models.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobEvent {
    Row {
        row_id: String,
        stage: StageId,
        state: StageState,
        #[serde(skip_serializing_if = "Option::is_none")]
        progress: Option<Progress>,
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        duration_seconds: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        suggested_name: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<AppError>,
    },
    Done {
        state: JobEnd,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<AppError>,
    },
}

impl JobEvent {
    fn row(row_id: &str, stage: StageId, state: StageState) -> JobEvent {
        JobEvent::Row {
            row_id: row_id.to_string(),
            stage,
            state,
            progress: None,
            title: None,
            duration_seconds: None,
            suggested_name: None,
            error: None,
        }
    }

    fn failed(row_id: &str, stage: StageId, e: AppError) -> JobEvent {
        JobEvent::Row {
            row_id: row_id.to_string(),
            stage,
            state: StageState::Failed,
            progress: None,
            title: None,
            duration_seconds: None,
            suggested_name: None,
            error: Some(e),
        }
    }
}

pub type Sink = dyn Fn(JobEvent) + Send + Sync;

struct RowReporter<'a> {
    row_id: &'a str,
    sink: &'a Sink,
}

impl Reporter for RowReporter<'_> {
    fn stage(
        &self,
        stage: StageId,
        state: StageState,
        progress: Option<Progress>,
        error: Option<&AppError>,
    ) {
        (self.sink)(JobEvent::Row {
            row_id: self.row_id.to_string(),
            stage,
            state,
            progress,
            title: None,
            duration_seconds: None,
            suggested_name: None,
            error: error.cloned(),
        });
    }

    fn video(&self, title: &str, duration_seconds: f64) {
        (self.sink)(JobEvent::Row {
            row_id: self.row_id.to_string(),
            stage: StageId::Probe,
            state: StageState::Running,
            progress: None,
            title: Some(title.to_string()),
            duration_seconds: Some(duration_seconds),
            suggested_name: None,
            error: None,
        });
    }
}

fn err(code: AppErrorCode, message: &str) -> AppError {
    AppError::new(code, message, None)
}

fn url_error() -> AppError {
    err(AppErrorCode::InvalidUrl, "The URL is not valid")
}

/// Why the source of a row cannot be used. A picked file that is gone is named – its path
/// came from the dialog of the system.
fn source_error(reason: urls::UrlReason, raw: &str) -> AppError {
    match reason {
        urls::UrlReason::FileMissing => AppError::new(
            AppErrorCode::NotFound,
            "The video file is missing",
            Some(Path::new(raw)),
        ),
        _ => url_error(),
    }
}

fn target_error(reason: TargetReason) -> AppError {
    match reason {
        TargetReason::Name(_) => err(
            AppErrorCode::InvalidTargetName,
            "The target name is not valid",
        ),
        TargetReason::Duplicate => err(
            AppErrorCode::DuplicateTargetName,
            "The target name is used twice",
        ),
        TargetReason::Exists => err(
            AppErrorCode::TargetExists,
            "The folder exists and is not ours",
        ),
        TargetReason::Manifest => err(
            AppErrorCode::ManifestInvalid,
            "The manifest in the folder cannot be read",
        ),
        TargetReason::DirMissing => err(
            AppErrorCode::TargetDirMissing,
            "The target folder is missing",
        ),
    }
}

/// Refuses a spec that is too large before anything starts.
pub fn check_spec(spec: &JobSpec) -> Result<(), AppError> {
    let ids: Vec<&str> = match spec {
        JobSpec::SuggestNames { rows, .. } => rows.iter().map(|r| r.id.as_str()).collect(),
        JobSpec::Process { rows, .. } => rows.iter().map(|r| r.id.as_str()).collect(),
    };
    if ids.is_empty() || ids.len() > MAX_URLS {
        return Err(err(AppErrorCode::TooMany, "A job takes 1 to 200 rows"));
    }
    if ids
        .iter()
        .any(|id| id.is_empty() || id.chars().count() > MAX_ID_CHARS)
    {
        return Err(err(AppErrorCode::TooMany, "A row id is empty or too long"));
    }
    Ok(())
}

type MakeEnv<'a> = dyn FnOnce(Needs) -> Result<Env, AppError> + 'a;
/// Whether a text is a file the user picked in the dialog.
pub type Picked<'a> = dyn Fn(&str) -> bool + 'a;

fn process(
    target_dir: &str,
    rows: &[RowInput],
    picked: &Picked,
    make_env: Box<MakeEnv>,
    cancel: &Cancel,
    sink: &Sink,
) -> (JobEnd, Option<AppError>) {
    let dir = Path::new(target_dir);
    let checks = target::check_rows(dir, rows, picked);
    let mut errors = false;
    for c in checks.iter().filter(|c| !c.ok) {
        errors = true;
        let raw = rows
            .iter()
            .find(|r| r.id == c.id)
            .map_or("", |r| r.url.as_str());
        let e = match (c.url_reason, c.target_reason) {
            (Some(r), _) => source_error(r, raw),
            (None, Some(r)) => target_error(r),
            (None, None) => err(AppErrorCode::Internal, "The row cannot be used"),
        };
        sink(JobEvent::failed(&c.id, StageId::Probe, e));
    }
    let mut runnable = Vec::new();
    for (_, row) in checks.iter().zip(rows).filter(|(c, _)| c.ok) {
        // asked again: this is the source that is read
        match sources::check(&row.url, picked) {
            Ok(source) => runnable.push((row, source)),
            Err(reason) => {
                errors = true;
                sink(JobEvent::failed(
                    &row.id,
                    StageId::Probe,
                    source_error(reason, &row.url),
                ));
            }
        }
    }
    if runnable.is_empty() {
        return (JobEnd::DoneWithErrors, None);
    }
    // the programs are looked for only now: a list of mistakes needs none – and a job of
    // files only needs no yt-dlp
    let needs = Needs {
        yt_dlp: runnable.iter().any(|(_, s)| s.file().is_none()),
    };
    let env = match make_env(needs) {
        Ok(env) => env,
        Err(e) => return (JobEnd::Failed, Some(e)),
    };
    for (row, source) in &runnable {
        if cancel.is_cancelled() {
            return (JobEnd::Cancelled, None);
        }
        let reporter = RowReporter {
            row_id: &row.id,
            sink,
        };
        match pipeline::run_video(&env, dir, &row.target_name, source, cancel, &reporter) {
            Ok(None) => {}
            Ok(Some(_)) => errors = true,
            Err(e) if e.code == AppErrorCode::Cancelled => return (JobEnd::Cancelled, None),
            Err(e) => {
                errors = true;
                sink(JobEvent::failed(&row.id, StageId::Probe, e));
            }
        }
    }
    (
        if errors {
            JobEnd::DoneWithErrors
        } else {
            JobEnd::Done
        },
        None,
    )
}

fn suggest(
    rows: &[UrlRow],
    make_env: Box<MakeEnv>,
    cancel: &Cancel,
    sink: &Sink,
) -> (JobEnd, Option<AppError>) {
    let env = match make_env(Needs { yt_dlp: true }) {
        Ok(env) => env,
        Err(e) => return (JobEnd::Failed, Some(e)),
    };
    // nothing is written: any existing folder will do as the working folder
    let cwd = std::env::temp_dir();
    let mut errors = false;
    for row in rows {
        if cancel.is_cancelled() {
            return (JobEnd::Cancelled, None);
        }
        let Ok(url) = urls::check_one(&row.url) else {
            errors = true;
            sink(JobEvent::failed(&row.id, StageId::Probe, url_error()));
            continue;
        };
        sink(JobEvent::row(&row.id, StageId::Probe, StageState::Running));
        match pipeline::probe(&env, &cwd, &url, cancel) {
            Ok(info) => sink(JobEvent::Row {
                row_id: row.id.clone(),
                stage: StageId::Probe,
                state: StageState::Done,
                progress: None,
                suggested_name: Some(target::suggest_name(&info.title)).filter(|n| !n.is_empty()),
                title: Some(info.title),
                duration_seconds: Some(info.duration),
                error: None,
            }),
            Err(e) if e.code == AppErrorCode::Cancelled => return (JobEnd::Cancelled, None),
            Err(e) => {
                errors = true;
                sink(JobEvent::failed(&row.id, StageId::Probe, e));
            }
        }
    }
    (
        if errors {
            JobEnd::DoneWithErrors
        } else {
            JobEnd::Done
        },
        None,
    )
}

/// Runs a job to its end on the calling thread and reports through `sink` – the last event
/// is always `done`.
pub fn run_job(
    spec: &JobSpec,
    picked: &Picked,
    make_env: Box<MakeEnv>,
    cancel: &Cancel,
    sink: &Sink,
) -> JobEnd {
    let cookies = match spec {
        JobSpec::Process {
            cookies_browser, ..
        }
        | JobSpec::SuggestNames {
            cookies_browser, ..
        } => *cookies_browser,
    };
    // the one choice of the window that reaches yt-dlp: a name out of eight
    let make_env: Box<MakeEnv> = Box::new(move |needs| {
        let mut env = make_env(needs)?;
        env.programs.cookies_browser = cookies;
        Ok(env)
    });
    let (state, error) = match spec {
        JobSpec::Process {
            target_dir, rows, ..
        } => process(target_dir, rows, picked, make_env, cancel, sink),
        JobSpec::SuggestNames { rows, .. } => suggest(rows, make_env, cancel, sink),
    };
    sink(JobEvent::Done { state, error });
    state
}

/// One job at a time.
#[derive(Default)]
pub struct JobManager {
    current: Mutex<Option<(u64, Cancel)>>,
    next: AtomicU64,
}

impl JobManager {
    /// Starts the job on its own thread. `job_busy` while another one runs.
    pub fn start(
        self: &Arc<Self>,
        spec: JobSpec,
        picked: Arc<PickedFiles>,
        make_env: Box<dyn FnOnce(Needs) -> Result<Env, AppError> + Send>,
        sink: Box<dyn Fn(JobEvent) + Send + Sync>,
    ) -> Result<u64, AppError> {
        check_spec(&spec)?;
        let cancel = Cancel::new();
        let id = self.next.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
            if current.is_some() {
                return Err(err(AppErrorCode::JobBusy, "A job runs already"));
            }
            *current = Some((id, cancel.clone()));
        }
        let manager = self.clone();
        let spawned = std::thread::Builder::new()
            .name("kn-job".into())
            .spawn(move || {
                run_job(
                    &spec,
                    &|raw| picked.contains(raw),
                    make_env,
                    &cancel,
                    &*sink,
                );
                *manager.current.lock().unwrap_or_else(|e| e.into_inner()) = None;
            });
        if let Err(e) = spawned {
            *self.current.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Err(err(
                AppErrorCode::Internal,
                &format!("The job could not start: {e}"),
            ));
        }
        Ok(id)
    }

    /// Cancels the job `id` (nothing happens when another one runs, or none).
    pub fn cancel(&self, id: u64) {
        if let Some((running, cancel)) = &*self.current.lock().unwrap_or_else(|e| e.into_inner())
            && *running == id
        {
            cancel.cancel();
        }
    }

    /// Cancels whatever runs – for the end of the app: no program may outlive the window.
    pub fn cancel_all(&self) {
        if let Some((_, cancel)) = &*self.current.lock().unwrap_or_else(|e| e.into_inner()) {
            cancel.cancel();
        }
    }

    /// Runs `f` while no job runs – and none can start meanwhile. `job_busy` otherwise. For
    /// what changes the folder of a video by hand: a running job holds its manifest in memory
    /// and would write over the change.
    pub fn when_idle<T>(&self, f: impl FnOnce() -> Result<T, AppError>) -> Result<T, AppError> {
        let current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if current.is_some() {
            return Err(err(AppErrorCode::JobBusy, "A job runs already"));
        }
        f()
    }

    pub fn busy(&self) -> bool {
        self.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::pipeline::tests::{ANALYSIS, Fixture, SUMMARY, URL, cancel_when, fixed};
    use std::time::{Duration, Instant};

    type Events = Arc<Mutex<Vec<JobEvent>>>;
    type BoxedSink = Box<dyn Fn(JobEvent) + Send + Sync>;

    fn collect() -> (Events, BoxedSink) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let e2 = events.clone();
        (events, Box::new(move |e| e2.lock().unwrap().push(e)))
    }

    fn row(id: &str, url: &str, name: &str) -> RowInput {
        RowInput {
            id: id.into(),
            url: url.into(),
            target_name: name.into(),
        }
    }

    fn brief(events: &[JobEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|e| match e {
                JobEvent::Row {
                    progress: Some(_), ..
                } => None,
                JobEvent::Row {
                    state: StageState::Running,
                    title: None,
                    ..
                } => None,
                JobEvent::Row {
                    row_id,
                    stage,
                    state,
                    error,
                    title,
                    ..
                } => Some(format!(
                    "{row_id} {stage:?} {state:?}{}{}",
                    error
                        .as_ref()
                        .map(|e| format!(" {:?}", e.code))
                        .unwrap_or_default(),
                    title
                        .as_ref()
                        .map(|t| format!(" «{t}»"))
                        .unwrap_or_default()
                )),
                JobEvent::Done { state, error } => Some(format!(
                    "done {state:?}{}",
                    error
                        .as_ref()
                        .map(|e| format!(" {:?}", e.code))
                        .unwrap_or_default()
                )),
            })
            .collect()
    }

    #[test]
    fn the_spec_from_the_window() {
        let s: JobSpec = serde_json::from_str(
            r#"{"kind":"process","targetDir":"/t","rows":[{"id":"1","url":"https://a.example","targetName":"x"}]}"#,
        )
        .unwrap();
        assert_eq!(
            s,
            JobSpec::Process {
                cookies_browser: None,
                target_dir: "/t".into(),
                rows: vec![row("1", "https://a.example", "x")]
            }
        );
        let s: JobSpec =
            serde_json::from_str(r#"{"kind":"suggestNames","rows":[{"id":"1","url":"u"}]}"#)
                .unwrap();
        assert!(check_spec(&s).is_ok());
        // nothing but what we know: no program, no argument, no path of a file
        for bad in [
            r#"{"kind":"process","targetDir":"/t","rows":[],"program":"/bin/sh"}"#,
            r#"{"kind":"process","targetDir":"/t","rows":[{"id":"1","url":"u","targetName":"x","args":["--exec"]}]}"#,
            r#"{"kind":"shell","command":"rm -rf"}"#,
            // a browser is one of eight names – no profile, no keyring, no file
            r#"{"kind":"suggestNames","rows":[{"id":"1","url":"u"}],"cookiesBrowser":"chrome:Profile 1"}"#,
            r#"{"kind":"process","targetDir":"/t","rows":[],"cookiesBrowser":"/tmp/cookies.txt"}"#,
            r#"{"kind":"process","targetDir":"/t","rows":[],"cookies":"/tmp/cookies.txt"}"#,
        ] {
            assert!(serde_json::from_str::<JobSpec>(bad).is_err(), "{bad}");
        }
        assert_eq!(
            check_spec(&JobSpec::SuggestNames {
                rows: vec![],
                cookies_browser: None
            })
            .unwrap_err()
            .code,
            AppErrorCode::TooMany
        );
        let many = (0..=MAX_URLS)
            .map(|i| UrlRow {
                id: i.to_string(),
                url: String::new(),
            })
            .collect();
        assert_eq!(
            check_spec(&JobSpec::SuggestNames {
                rows: many,
                cookies_browser: None
            })
            .unwrap_err()
            .code,
            AppErrorCode::TooMany
        );
        let long = vec![UrlRow {
            id: "x".repeat(MAX_ID_CHARS + 1),
            url: String::new(),
        }];
        assert_eq!(
            check_spec(&JobSpec::SuggestNames {
                rows: long,
                cookies_browser: None
            })
            .unwrap_err()
            .code,
            AppErrorCode::TooMany
        );
    }

    #[test]
    fn rows_with_mistakes_are_reported_and_the_others_run() {
        let f = Fixture::new();
        std::fs::create_dir(f.dir("fremd")).unwrap();
        let spec = JobSpec::Process {
            cookies_browser: None,
            target_dir: f.target.to_string_lossy().into_owned(),
            rows: vec![
                row("a", "htps://kaputt", "eins"),
                row("b", URL, ""),
                row("c", URL, "fremd"),
                row("d", URL, "gut"),
                row("e", URL, "Doppelt"),
                row("f", URL, "doppelt"),
            ],
        };
        let (events, sink) = collect();
        let provider = fixed(vec![Ok(SUMMARY.into()), Ok(ANALYSIS.into())]);
        let env = f.env(Some(provider));
        let end = run_job(
            &spec,
            &|_| false,
            Box::new(move |_| Ok(env)),
            &Cancel::new(),
            &*sink,
        );
        assert_eq!(end, JobEnd::DoneWithErrors);
        let b = brief(&events.lock().unwrap());
        assert_eq!(
            b[..5],
            [
                "a Probe Failed InvalidUrl",
                "b Probe Failed InvalidTargetName",
                "c Probe Failed TargetExists",
                "e Probe Failed DuplicateTargetName",
                "f Probe Failed DuplicateTargetName"
            ]
        );
        assert_eq!(b[5], "d Probe Running «Ein Probe-Video | mit Strich»");
        assert_eq!(b[6], "d Probe Done");
        assert_eq!(b.last().unwrap(), "done DoneWithErrors");
        assert!(f.dir("gut").join("remake-prompt.md").is_file());
        assert!(!f.dir("eins").exists() && !f.dir("Doppelt").exists());
        assert_eq!(std::fs::read_dir(f.dir("fremd")).unwrap().count(), 0);
        // the wire format
        let events = events.lock().unwrap();
        let json = serde_json::to_value(&events[0]).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "row", "rowId": "a", "stage": "probe", "state": "failed",
            "error": { "code": "invalid_url", "message": "The URL is not valid", "path": null } })
        );
        let json = serde_json::to_value(events.last().unwrap()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "type": "done", "state": "doneWithErrors" })
        );
        let with_progress = events
            .iter()
            .find(|e| {
                matches!(
                    e,
                    JobEvent::Row {
                        progress: Some(_),
                        ..
                    }
                )
            })
            .unwrap();
        let json = serde_json::to_value(with_progress).unwrap();
        assert_eq!(json["state"], "running");
        assert!(json["progress"]["fraction"].is_number() || json["progress"]["fraction"].is_null());
    }

    #[test]
    fn two_videos_one_after_the_other_and_no_programs_no_job() {
        let f = Fixture::new();
        let spec = JobSpec::Process {
            cookies_browser: None,
            target_dir: f.target.to_string_lossy().into_owned(),
            rows: vec![
                row("1", URL, "erstes"),
                row("2", "https://www.youtube.com/watch?v=zweites", "zweites ü"),
            ],
        };
        let (events, sink) = collect();
        let env = f.env(None);
        assert_eq!(
            run_job(
                &spec,
                &|_| false,
                Box::new(move |_| Ok(env)),
                &Cancel::new(),
                &*sink
            ),
            JobEnd::Done
        );
        for name in ["erstes", "zweites ü"] {
            assert!(f.dir(name).join("notes.md").is_file(), "{name}");
            assert!(
                f.dir(name).join("ai/summary.request.md").is_file(),
                "{name}"
            );
        }
        assert_eq!(
            f.manifest("zweites ü").source.url,
            "https://www.youtube.com/watch?v=zweites"
        );
        let b = brief(&events.lock().unwrap());
        let first_of_second = b.iter().position(|l| l.starts_with("2 ")).unwrap();
        assert!(
            b[..first_of_second].iter().all(|l| l.starts_with("1 ")),
            "the first video is finished first"
        );
        assert_eq!(b.last().unwrap(), "done Done");
        // the programs are missing: the job says so and writes nothing
        let (events, sink) = collect();
        let spec = JobSpec::Process {
            cookies_browser: None,
            target_dir: f.target.to_string_lossy().into_owned(),
            rows: vec![row("1", URL, "drittes")],
        };
        let end = run_job(
            &spec,
            &|_| false,
            Box::new(|_| Err(err(AppErrorCode::ToolMissing, "yt-dlp was not found"))),
            &Cancel::new(),
            &*sink,
        );
        assert_eq!(end, JobEnd::Failed);
        assert_eq!(brief(&events.lock().unwrap()), ["done Failed ToolMissing"]);
        assert!(!f.dir("drittes").exists());
        // only mistakes in the list: the programs are not even looked for
        let (events, sink) = collect();
        let spec = JobSpec::Process {
            cookies_browser: None,
            target_dir: f.target.to_string_lossy().into_owned(),
            rows: vec![row("1", "x", "y")],
        };
        let end = run_job(
            &spec,
            &|_| false,
            Box::new(|_| panic!("not needed")),
            &Cancel::new(),
            &*sink,
        );
        assert_eq!(end, JobEnd::DoneWithErrors);
        assert_eq!(
            brief(&events.lock().unwrap()),
            ["1 Probe Failed InvalidUrl", "done DoneWithErrors"]
        );
    }

    #[test]
    fn a_job_of_files_needs_no_yt_dlp_and_only_picked_files_are_read() {
        let f = Fixture::new();
        let text = |s: &crate::sources::Source| s.file().unwrap().to_str().unwrap().to_string();
        let chosen = text(&f.local_video("Gewählt.mp4"));
        let other = text(&f.local_video("Nicht gewählt.mp4"));
        let picked = PickedFiles::default();
        assert!(picked.add(&chosen));
        let is_picked = |raw: &str| picked.contains(raw);
        let needs_seen = Arc::new(Mutex::new(None));
        let run = |rows: Vec<RowInput>| {
            let spec = JobSpec::Process {
                cookies_browser: None,
                target_dir: f.target.to_string_lossy().into_owned(),
                rows,
            };
            let (events, sink) = collect();
            let env = f.env(None);
            let seen = needs_seen.clone();
            let end = run_job(
                &spec,
                &is_picked,
                Box::new(move |needs| {
                    *seen.lock().unwrap() = Some(needs);
                    Ok(env)
                }),
                &Cancel::new(),
                &*sink,
            );
            (end, brief(&events.lock().unwrap()))
        };
        // a file from the dialog runs; a path nobody picked is just text that is no URL
        let (end, b) = run(vec![row("1", &chosen, "datei"), row("2", &other, "fremd")]);
        assert_eq!(end, JobEnd::DoneWithErrors);
        assert_eq!(b[0], "2 Probe Failed InvalidUrl");
        assert_eq!(b[1], "1 Probe Running «Gewählt»");
        assert_eq!(*needs_seen.lock().unwrap(), Some(Needs { yt_dlp: false }));
        assert!(f.dir("datei").join("video.mp4").is_file());
        assert!(
            !f.dir("fremd").exists(),
            "the file nobody picked was not read"
        );
        assert!(f.calls("yt-calls.log").is_empty());
        assert!(
            f.manifest("datei").source.url.starts_with("file:///"),
            "the manifest names the file as its address"
        );
        // a URL in the list: now yt-dlp is needed
        let (end, _) = run(vec![row("1", &chosen, "datei"), row("3", URL, "netz")]);
        assert_eq!(end, JobEnd::Done);
        assert_eq!(*needs_seen.lock().unwrap(), Some(Needs { yt_dlp: true }));
        // the picked file is gone: the row says so, nothing starts
        std::fs::remove_file(&chosen).unwrap();
        *needs_seen.lock().unwrap() = None;
        let (end, b) = run(vec![row("1", &chosen, "weg")]);
        assert_eq!(end, JobEnd::DoneWithErrors);
        assert_eq!(b, ["1 Probe Failed NotFound", "done DoneWithErrors"]);
        assert_eq!(*needs_seen.lock().unwrap(), None);
        assert!(!f.dir("weg").exists());
    }

    #[test]
    fn a_sign_in_wall_is_named_and_the_chosen_browser_reaches_yt_dlp() {
        let f = Fixture::new();
        let ask = |json: &str| -> Vec<String> {
            let spec: JobSpec = serde_json::from_str(json).unwrap();
            let (events, sink) = collect();
            let env = f.env(None);
            run_job(
                &spec,
                &|_| false,
                Box::new(move |_| Ok(env)),
                &Cancel::new(),
                &*sink,
            );
            brief(&events.lock().unwrap())
        };
        let rows = format!(r#""rows":[{{"id":"1","url":"{URL}"}}]"#);
        // the site wants a sign-in: its own code, so the window can say what helps
        f.flag("probe-sign-in", true);
        let events = ask(&format!(r#"{{"kind":"suggestNames",{rows}}}"#));
        assert!(
            events.contains(&"1 Probe Failed SignInRequired".to_string()),
            "{events:?}"
        );
        assert!(!f.calls("yt-calls.log")[0].contains("cookies"));
        // with a browser named for this job, yt-dlp is told to read its cookies
        f.flag("probe-sign-in", false);
        let events = ask(&format!(
            r#"{{"kind":"suggestNames",{rows},"cookiesBrowser":"firefox"}}"#
        ));
        assert_eq!(events.last().unwrap(), "done Done");
        let calls = f.calls("yt-calls.log");
        assert!(
            calls[1].contains(" --cookies-from-browser=firefox "),
            "{}",
            calls[1]
        );
        // … and the next job without one reads none
        ask(&format!(r#"{{"kind":"suggestNames",{rows}}}"#));
        assert!(!f.calls("yt-calls.log")[2].contains("cookies"));
    }

    #[test]
    fn names_are_proposed_from_the_titles() {
        let f = Fixture::new();
        let spec = JobSpec::SuggestNames {
            cookies_browser: None,
            rows: vec![
                UrlRow {
                    id: "1".into(),
                    url: URL.into(),
                },
                UrlRow {
                    id: "2".into(),
                    url: "kein url".into(),
                },
            ],
        };
        let (events, sink) = collect();
        let env = f.env(None);
        assert_eq!(
            run_job(
                &spec,
                &|_| false,
                Box::new(move |_| Ok(env)),
                &Cancel::new(),
                &*sink
            ),
            JobEnd::DoneWithErrors
        );
        let events = events.lock().unwrap();
        let done = events
            .iter()
            .find_map(|e| match e {
                JobEvent::Row {
                    row_id,
                    state: StageState::Done,
                    suggested_name,
                    title,
                    duration_seconds,
                    ..
                } => Some((
                    row_id.clone(),
                    suggested_name.clone(),
                    title.clone(),
                    *duration_seconds,
                )),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            done,
            (
                "1".to_string(),
                Some("ein-probe-video-mit-strich".to_string()),
                Some("Ein Probe-Video | mit Strich".to_string()),
                Some(9.0)
            )
        );
        assert_eq!(brief(&events).last().unwrap(), "done DoneWithErrors");
        assert_eq!(
            std::fs::read_dir(&f.target).unwrap().count(),
            0,
            "nothing is written"
        );
        assert_eq!(f.calls("yt-calls.log").len(), 1);
    }

    #[test]
    fn one_job_at_a_time_and_a_cancel_ends_it() {
        let f = Fixture::new();
        f.flag("download-hang", true);
        let manager = Arc::new(JobManager::default());
        let spec = JobSpec::Process {
            cookies_browser: None,
            target_dir: f.target.to_string_lossy().into_owned(),
            rows: vec![row("1", URL, "v")],
        };
        let (events, sink) = collect();
        let env = f.env(None);
        let id = manager
            .start(
                spec.clone(),
                Arc::default(),
                Box::new(move |_| Ok(env)),
                sink,
            )
            .unwrap();
        assert!(manager.busy());
        // while it runs, nothing changes a folder by hand
        let e = manager.when_idle(|| Ok(())).unwrap_err();
        assert_eq!(e.code, AppErrorCode::JobBusy);
        let (_, other) = collect();
        let e = manager
            .start(
                spec,
                Arc::default(),
                Box::new(|_| panic!("never asked")),
                other,
            )
            .unwrap_err();
        assert_eq!(e.code, AppErrorCode::JobBusy);
        // wait until the download hangs, then cancel through the manager
        let started = Cancel::new();
        cancel_when(f.dir("v").join("video.webm.part"), started.clone())
            .join()
            .unwrap();
        manager.cancel(id + 99);
        assert!(manager.busy(), "another id cancels nothing");
        manager.cancel(id);
        let until = Instant::now() + Duration::from_secs(15);
        while manager.busy() {
            assert!(Instant::now() < until, "the job did not end");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            brief(&events.lock().unwrap()).last().unwrap(),
            "done Cancelled"
        );
        assert_eq!(manager.when_idle(|| Ok(7)).unwrap(), 7);
        assert!(!f.dir("v").join("video.webm").exists());
        // the next job may start
        f.flag("download-hang", false);
        let (events, sink) = collect();
        let env = f.env(None);
        let spec = JobSpec::Process {
            cookies_browser: None,
            target_dir: f.target.to_string_lossy().into_owned(),
            rows: vec![row("1", URL, "v")],
        };
        manager
            .start(spec, Arc::default(), Box::new(move |_| Ok(env)), sink)
            .unwrap();
        while manager.busy() {
            assert!(Instant::now() < until + Duration::from_secs(15));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(brief(&events.lock().unwrap()).last().unwrap(), "done Done");
    }
}
