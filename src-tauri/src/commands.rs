//! The thin command layer: validate, hand blocking work to a worker, map errors. No logic
//! here – it lives in the pure modules. Commands are never synchronous: a synchronous command
//! runs on the main thread in Tauri 2 and freezes the window (test `command_rules`).
//!
//! The window sends URLs, target names, typed settings and the names of things – never a
//! program, a path to a program or an argument. Paths it sends are the opaque strings it got
//! from here before (the target folder).

use crate::about::{self, AppInfo};
use crate::ai::AiProvider;
use crate::ai::anthropic::{API_URL, Anthropic};
use crate::ai::claude_cli::ClaudeCli;
use crate::disk_access::{self, DiskAccess};
use crate::error::{AppError, AppErrorCode};
use crate::jobs::{JobEvent, JobManager, JobSpec};
use crate::pipeline::{self, Env, Needs};
use crate::proc::child_env;
use crate::result::{self, ArtefactKind, SlideTokens, VideoResult};
use crate::secrets::{self, KeyStore, Keychain, Secret};
use crate::settings::{self, AiProviderKind, Settings, SettingsFile};
use crate::sources::{self, Picked, PickedFiles};
use crate::target::{self, RowCheck, RowInput};
use crate::tools::{self, ToolsReport};
use crate::urls::{self, DropInput, DroppedLinks, MAX_URLS, UrlLines};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};

/// The account of the API key in the keychain.
pub const ANTHROPIC_ACCOUNT: &str = "ai:anthropic";
/// Text handed over at once (clipboard, production rules) is bounded before it is looked at.
const MAX_TEXT: usize = 256 * 1024;

/// What the commands share.
#[derive(Default)]
pub struct AppState {
    pub jobs: Arc<JobManager>,
    pub tokens: Arc<SlideTokens>,
    /// The video files the user chose in the dialog during this session – only these are
    /// read as sources.
    pub picked: Arc<PickedFiles>,
    /// Slide pictures being read right now.
    pub slide_reads: Arc<std::sync::atomic::AtomicUsize>,
    keys: OnceLock<Arc<Keychain>>,
}

impl AppState {
    /// The keychain is set up on first use (it may ask the system).
    fn keys(&self) -> Arc<Keychain> {
        self.keys.get_or_init(|| Arc::new(Keychain::new())).clone()
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    what: &str,
    f: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::new(AppErrorCode::Internal, format!("{what} failed: {e}"), None))?
}

fn config_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, AppError> {
    app.path().app_config_dir().map_err(|e| {
        AppError::new(
            AppErrorCode::Io,
            format!("No configuration folder: {e}"),
            None,
        )
    })
}

fn too_much(text: &str) -> Result<(), AppError> {
    if text.len() > MAX_TEXT {
        return Err(AppError::new(
            AppErrorCode::TooMany,
            "The text is too long",
            None,
        ));
    }
    Ok(())
}

/// Name, version and platform of the running app.
#[tauri::command]
pub async fn get_app_info<R: Runtime>(app: AppHandle<R>) -> Result<AppInfo, AppError> {
    let package = app.package_info();
    Ok(about::app_info(&package.name, &package.version.to_string()))
}

fn find_tools(settings: &Settings) -> (ToolsReport, Vec<(String, String)>, Vec<PathBuf>) {
    let env = tools::env::tool_env();
    let dirs = tools::path_dirs(&env);
    let report = tools::report(&settings.tool_settings(), &dirs, &env, tools::today_days());
    (report, env, dirs)
}

/// Looks for yt-dlp, ffmpeg and a JavaScript runtime and asks each for its version. Starts
/// only local programs with `--version`; nothing goes to the network.
#[tauri::command]
pub async fn tool_status<R: Runtime>(app: AppHandle<R>) -> Result<ToolsReport, AppError> {
    let config = config_dir(&app)?;
    blocking("Looking for the tools", move || {
        Ok(find_tools(&settings::load(&config).settings).0)
    })
    .await
}

#[tauri::command]
pub async fn load_settings<R: Runtime>(app: AppHandle<R>) -> Result<SettingsFile, AppError> {
    let config = config_dir(&app)?;
    blocking("Reading the settings", move || Ok(settings::load(&config))).await
}

/// Saves the settings and gives back what was written (every value in its range).
#[tauri::command]
pub async fn save_settings<R: Runtime>(
    app: AppHandle<R>,
    settings: Settings,
) -> Result<Settings, AppError> {
    let config = config_dir(&app)?;
    blocking("Saving the settings", move || {
        settings::save_from_window(&config, &settings)
    })
    .await
}

/// Lets the user choose the model file of the speech recogniser in the dialog of the system.
/// `None`: cancelled. Only this dialog sets the path – the window cannot.
#[tauri::command]
pub async fn pick_whisper_model<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
) -> Result<Option<String>, AppError> {
    let config = config_dir(&app)?;
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter("whisper.cpp (ggml)", &["bin"]);
    let Some(file) = dialog.pick_file().await else {
        return Ok(None);
    };
    let Some(path) = file.path().to_str().map(str::to_string) else {
        return Err(AppError::new(
            AppErrorCode::Io,
            "The file name is no text",
            None,
        ));
    };
    blocking("Saving the settings", move || {
        if !crate::transcript::whisper::valid_model(Path::new(&path)) {
            return Err(AppError::new(
                AppErrorCode::InvalidSettings,
                "This is no model file",
                Some(Path::new(&path)),
            ));
        }
        let saved = settings::set_whisper_model(&config, &path)?;
        Ok(Some(saved.whisper.model_path))
    })
    .await
}

/// Forgets the model file of the speech recogniser.
#[tauri::command]
pub async fn clear_whisper_model<R: Runtime>(app: AppHandle<R>) -> Result<(), AppError> {
    let config = config_dir(&app)?;
    blocking("Saving the settings", move || {
        settings::set_whisper_model(&config, "").map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn load_production_rules<R: Runtime>(app: AppHandle<R>) -> Result<String, AppError> {
    let config = config_dir(&app)?;
    blocking("Reading the production rules", move || {
        settings::load_rules(&config)
    })
    .await
}

#[tauri::command]
pub async fn save_production_rules<R: Runtime>(
    app: AppHandle<R>,
    text: String,
) -> Result<(), AppError> {
    too_much(&text)?;
    let config = config_dir(&app)?;
    blocking("Saving the production rules", move || {
        settings::save_rules(&config, &text)
    })
    .await
}

/// Lets the user choose the target folder in the dialog of the system. `None`: cancelled.
/// The choice is remembered in the settings.
#[tauri::command]
pub async fn pick_target_dir<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
) -> Result<Option<String>, AppError> {
    let config = config_dir(&app)?;
    let c = config.clone();
    // the look at the disk happens on a worker, not on the runtime
    let last = blocking("Reading the settings", move || {
        let dir = settings::load(&c).settings.target.dir;
        Ok(Some(dir).filter(|d| Path::new(d).is_dir()))
    })
    .await?;
    let mut dialog = rfd::AsyncFileDialog::new().set_parent(&window);
    if let Some(last) = &last {
        dialog = dialog.set_directory(last);
    }
    let Some(folder) = dialog.pick_folder().await else {
        return Ok(None);
    };
    let Some(dir) = folder.path().to_str().map(str::to_string) else {
        return Err(AppError::new(
            AppErrorCode::Io,
            "The folder name is no text",
            None,
        ));
    };
    let chosen = dir.clone();
    blocking("Saving the settings", move || {
        let mut s = settings::load(&config).settings;
        s.target.dir = chosen;
        settings::save(&config, &s).map(|_| ())
    })
    .await?;
    Ok(Some(dir))
}

/// Lets the user choose video files of this machine in the dialog of the system. Each one
/// becomes a possible source of a row; a path that did not come through here is never read.
#[tauri::command]
pub async fn pick_video_files<R: Runtime>(
    state: State<'_, AppState>,
    window: WebviewWindow<R>,
) -> Result<Picked, AppError> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .add_filter("Video", &sources::VIDEO_EXTENSIONS);
    let Some(files) = dialog.pick_files().await else {
        return Ok(Picked::default());
    };
    let beyond = files.len().saturating_sub(MAX_URLS);
    let paths: Vec<PathBuf> = files
        .iter()
        .take(MAX_URLS)
        .map(|f| f.path().to_path_buf())
        .collect();
    let picked = state.picked.clone();
    blocking("Reading the chosen files", move || {
        let mut taken = sources::remember(&picked, &paths);
        taken.skipped += beyond;
        Ok(taken)
    })
    .await
}

/// Checks the rows of the list without the network: source, target name, duplicates, folder.
#[tauri::command]
pub async fn check_rows(
    state: State<'_, AppState>,
    target_dir: String,
    rows: Vec<RowInput>,
) -> Result<Vec<RowCheck>, AppError> {
    if rows.len() > MAX_URLS {
        return Err(AppError::new(AppErrorCode::TooMany, "Too many rows", None));
    }
    let picked = state.picked.clone();
    blocking("Checking the list", move || {
        Ok(target::check_rows(Path::new(&target_dir), &rows, &|raw| {
            picked.contains(raw)
        }))
    })
    .await
}

/// The URLs in a text (for "paste from the clipboard").
#[tauri::command]
pub async fn parse_url_lines(text: String) -> Result<UrlLines, AppError> {
    too_much(&text)?;
    Ok(urls::parse_lines(&text))
}

/// The links in what was dragged from a browser onto the window (design 007): every URL
/// checked like a pasted one, with the name its title suggests. No network, no disk.
#[tauri::command]
pub async fn parse_dropped_links(drop: DropInput) -> Result<DroppedLinks, AppError> {
    urls::parse_dropped(&drop)
        .ok_or_else(|| AppError::new(AppErrorCode::TooMany, "What was dropped is too much", None))
}

fn provider_of(
    settings: &Settings,
    keys: &dyn KeyStore,
    dirs: &[PathBuf],
    tool_env: &[(String, String)],
    app_version: &str,
) -> Result<Option<Arc<dyn AiProvider>>, AppError> {
    let kind = settings.ai.provider;
    if kind == AiProviderKind::Off {
        return Ok(None);
    }
    // nothing is sent anywhere before the user confirmed what goes where
    if !settings.ai.confirmed(kind) {
        return Err(AppError::new(
            AppErrorCode::InvalidSettings,
            "The AI provider was not confirmed",
            None,
        ));
    }
    Ok(Some(match kind {
        AiProviderKind::Off => unreachable!("handled above"),
        AiProviderKind::Anthropic => {
            let key = keys.get(ANTHROPIC_ACCOUNT)?.ok_or_else(|| {
                AppError::new(AppErrorCode::AiKeyMissing, "No API key is stored", None)
            })?;
            Arc::new(Anthropic {
                url: API_URL.to_string(),
                https_only: true,
                key,
                model: settings.ai.model.clone(),
                fallbacks: settings.ai.fallbacks,
                app_version: app_version.to_string(),
            })
        }
        AiProviderKind::ClaudeCli => {
            let program = tools::find_in(dirs, "claude").ok_or_else(|| {
                AppError::new(
                    AppErrorCode::ToolMissing,
                    "The Claude CLI was not found",
                    None,
                )
            })?;
            Arc::new(ClaudeCli {
                program,
                model: Some(settings.ai.model.clone()),
                child_env: child_env(tool_env),
            })
        }
    }))
}

/// Everything a job needs, read when it starts – nothing of it comes from the window.
fn job_env(
    config: &Path,
    keys: &dyn KeyStore,
    app_version: &str,
    needs: Needs,
) -> Result<Env, AppError> {
    let settings = settings::load(config).settings;
    let (report, tool_env, dirs) = find_tools(&settings);
    let (programs, mut tool_versions) = pipeline::programs_from(&report, needs)?;
    let whisper = pipeline::whisper_from(&report, &settings.whisper.model_path);
    if whisper.is_some() {
        tool_versions.whisper = report.whisper.version.clone().unwrap_or_default();
    }
    Ok(Env {
        programs,
        whisper,
        child_env: child_env(&tool_env),
        app_version: app_version.to_string(),
        tool_versions,
        max_height: settings.download.max_height,
        slides: settings.slides,
        ai_language: settings.ai.language,
        ai_images: settings.ai.images,
        ai_model: settings.ai.model.clone(),
        provider: provider_of(&settings, keys, &dirs, &tool_env, app_version)?,
        production_rules: settings::load_rules(config).unwrap_or_default(),
    })
}

/// Starts a job; its events arrive on `channel`, the last one is `done`.
#[tauri::command]
pub async fn start_job<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    spec: JobSpec,
    channel: Channel<JobEvent>,
) -> Result<u64, AppError> {
    let config = config_dir(&app)?;
    let version = app.package_info().version.to_string();
    let keys = state.keys();
    state.jobs.start(
        spec,
        state.picked.clone(),
        Box::new(move |needs| job_env(&config, &*keys, &version, needs)),
        Box::new(move |event| {
            // a window that is gone cannot be told
            let _ = channel.send(event);
        }),
    )
}

#[tauri::command]
pub async fn cancel_job(state: State<'_, AppState>, job_id: u64) -> Result<(), AppError> {
    state.jobs.cancel(job_id);
    Ok(())
}

/// What is in the folder of a video (`None`: no folder of ours with this name).
#[tauri::command]
pub async fn load_result(
    state: State<'_, AppState>,
    target_dir: String,
    target_name: String,
) -> Result<Option<VideoResult>, AppError> {
    let tokens = state.tokens.clone();
    blocking("Reading the result", move || {
        result::load_result(&target_dir, &target_name, &tokens)
    })
    .await
}

/// One of the texts of a video, named by its kind.
#[tauri::command]
pub async fn read_artefact(
    target_dir: String,
    target_name: String,
    kind: ArtefactKind,
) -> Result<String, AppError> {
    blocking("Reading the text", move || {
        result::read_artefact(&target_dir, &target_name, kind)
    })
    .await
}

/// Runs a change the user makes by hand in the folder of a video – never while a job runs –
/// and answers with the folder as it is afterwards.
async fn edit_then_load(
    state: State<'_, AppState>,
    target_dir: String,
    target_name: String,
    change: impl FnOnce(&str, &str) -> Result<(), AppError> + Send + 'static,
) -> Result<Option<VideoResult>, AppError> {
    let jobs = state.jobs.clone();
    let tokens = state.tokens.clone();
    blocking("Changing the folder", move || {
        jobs.when_idle(|| change(&target_dir, &target_name))?;
        result::load_result(&target_dir, &target_name, &tokens)
    })
    .await
}

/// Sorts slides out (or takes them back in) – named by their numbers. Nothing is deleted.
#[tauri::command]
pub async fn set_slides_excluded(
    state: State<'_, AppState>,
    target_dir: String,
    target_name: String,
    numbers: Vec<usize>,
    excluded: bool,
) -> Result<Option<VideoResult>, AppError> {
    edit_then_load(state, target_dir, target_name, move |dir, name| {
        crate::edit::set_slides_excluded(dir, name, &numbers, excluded)
    })
    .await
}

/// Writes the notes again from the slides and the transcript – also over edited notes.
#[tauri::command]
pub async fn rewrite_notes(
    state: State<'_, AppState>,
    target_dir: String,
    target_name: String,
) -> Result<Option<VideoResult>, AppError> {
    edit_then_load(state, target_dir, target_name, crate::edit::rewrite_notes).await
}

/// Hands a text the user edited back to the runs: the next one may write it again.
#[tauri::command]
pub async fn release_artefact(
    state: State<'_, AppState>,
    target_dir: String,
    target_name: String,
    kind: ArtefactKind,
) -> Result<Option<VideoResult>, AppError> {
    edit_then_load(state, target_dir, target_name, move |dir, name| {
        crate::edit::release_artefact(dir, name, kind)
    })
    .await
}

/// Saves a text the user edited: the notes, the summary or the remake prompt – named by kind.
#[tauri::command]
pub async fn save_artefact(
    state: State<'_, AppState>,
    target_dir: String,
    target_name: String,
    kind: ArtefactKind,
    text: String,
) -> Result<Option<VideoResult>, AppError> {
    if text.len() as u64 > pipeline::MAX_TEXT_FILE {
        return Err(AppError::new(
            AppErrorCode::TooMany,
            "The text is too long",
            None,
        ));
    }
    edit_then_load(state, target_dir, target_name, move |dir, name| {
        crate::edit::save_artefact(dir, name, kind, &text)
    })
    .await
}

/// Does this app have Full Disk Access (macOS)? Never raises a system prompt.
#[tauri::command]
pub async fn disk_access_status<R: Runtime>(app: AppHandle<R>) -> Result<DiskAccess, AppError> {
    let home = app.path().home_dir().ok();
    blocking("Checking Full Disk Access", move || {
        Ok(disk_access::status(home.as_deref()))
    })
    .await
}

/// Opens "Privacy & Security → Full Disk Access" of System Settings – a fixed address,
/// nothing from the window. The app grants nothing itself.
#[tauri::command]
pub async fn open_disk_access_settings() -> Result<(), AppError> {
    if !cfg!(target_os = "macos") {
        return Err(AppError::new(
            AppErrorCode::Io,
            "Full Disk Access exists only on macOS",
            None,
        ));
    }
    blocking("Opening System Settings", move || {
        // no shell; the one argument is a constant of ours
        std::process::Command::new("/usr/bin/open")
            .arg(disk_access::SETTINGS_URL)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|e| AppError::from_io(&e, Path::new("/usr/bin/open")))
            .and_then(|status| {
                if status.success() {
                    Ok(())
                } else {
                    Err(AppError::new(
                        AppErrorCode::Io,
                        "System Settings did not open",
                        None,
                    ))
                }
            })
    })
    .await
}

/// Shows the folder of a video (or the target folder) in the file manager of the system.
#[tauri::command]
pub async fn show_target_folder(
    target_dir: String,
    target_name: Option<String>,
) -> Result<(), AppError> {
    blocking("Showing the folder", move || {
        let dir = result::folder_to_show(&target_dir, target_name.as_deref())?;
        // no shell. The folder is *revealed* in the file manager, never opened: "opening" a
        // folder that is an app bundle would start it
        let mut cmd = if cfg!(target_os = "macos") {
            let mut c = std::process::Command::new("/usr/bin/open");
            c.arg("-R").arg(&dir);
            c
        } else if cfg!(windows) {
            let mut c = std::process::Command::new("explorer.exe");
            c.arg(format!("/select,{}", dir.display()));
            c
        } else {
            let mut c = std::process::Command::new("xdg-open");
            c.arg(&dir);
            c
        };
        // waited for, so no finished child is left behind
        cmd.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|_| ())
            .map_err(|e| AppError::from_io(&e, &dir))
    })
    .await
}

/// Whether an API key is stored – the key itself never comes back.
#[tauri::command]
pub async fn ai_key_status(state: State<'_, AppState>) -> Result<bool, AppError> {
    let keys = state.keys();
    blocking("Asking the keychain", move || {
        Ok(keys.get(ANTHROPIC_ACCOUNT)?.is_some())
    })
    .await
}

#[tauri::command]
pub async fn set_ai_key(state: State<'_, AppState>, key: Secret) -> Result<(), AppError> {
    if !secrets::valid_key(&key) {
        return Err(AppError::new(
            AppErrorCode::InvalidSettings,
            "This is no API key",
            None,
        ));
    }
    let keys = state.keys();
    blocking("Writing to the keychain", move || {
        keys.set(ANTHROPIC_ACCOUNT, &key)
    })
    .await
}

#[tauri::command]
pub async fn delete_ai_key(state: State<'_, AppState>) -> Result<(), AppError> {
    let keys = state.keys();
    blocking("Writing to the keychain", move || {
        keys.delete(ANTHROPIC_ACCOUNT)
    })
    .await
}

/// Pictures read at the same time; more are answered with 503.
pub const MAX_SLIDE_READS: usize = 8;

/// The answer for "too many at once".
pub fn slide_busy_response() -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(503)
        .header("retry-after", "1")
        .body(Vec::new())
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

/// The answer of the scheme `knslide`: the picture behind a token, or 404.
pub fn slide_response(tokens: &SlideTokens, path: &str) -> tauri::http::Response<Vec<u8>> {
    let (status, body) = match tokens.serve(path) {
        Some(bytes) => (200, bytes),
        None => (404, Vec::new()),
    };
    tauri::http::Response::builder()
        .status(status)
        .header("content-type", "image/jpeg")
        .header("cache-control", "no-store")
        .header("x-content-type-options", "nosniff")
        .body(body)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryKeys;
    use crate::settings::AiSettings;

    fn with(provider: AiProviderKind, consent: bool) -> Settings {
        Settings {
            ai: AiSettings {
                provider,
                consent: if consent { vec![provider] } else { vec![] },
                consent_version: settings::CONSENT_VERSION,
                consent_images: true,
                ..AiSettings::default()
            },
            ..Settings::default()
        }
    }

    #[test]
    fn a_provider_needs_the_users_consent_and_what_it_runs_on() {
        let keys = MemoryKeys::default();
        let none: Vec<PathBuf> = Vec::new();
        let p =
            |s: &Settings, k: &MemoryKeys, dirs: &[PathBuf]| provider_of(s, k, dirs, &[], "0.1.0");
        assert!(
            p(&with(AiProviderKind::Off, false), &keys, &none)
                .unwrap()
                .is_none()
        );
        // not confirmed: nothing is built, whatever is in the keychain
        keys.set(ANTHROPIC_ACCOUNT, &Secret::new("sk-x")).unwrap();
        let e = p(&with(AiProviderKind::Anthropic, false), &keys, &none)
            .err()
            .unwrap();
        assert_eq!(e.code, AppErrorCode::InvalidSettings);
        let ok = p(&with(AiProviderKind::Anthropic, true), &keys, &none)
            .unwrap()
            .unwrap();
        assert_eq!((ok.id(), ok.takes_images()), ("anthropic", true));
        // review 005: confirmed while no pictures were sent – and now they would be
        let mut text_only = with(AiProviderKind::Anthropic, true);
        text_only.ai.consent_images = false;
        assert_eq!(
            p(&text_only, &keys, &none).err().unwrap().code,
            AppErrorCode::InvalidSettings
        );
        text_only.ai.images = false;
        assert!(p(&text_only, &keys, &none).unwrap().is_some());
        keys.delete(ANTHROPIC_ACCOUNT).unwrap();
        assert_eq!(
            p(&with(AiProviderKind::Anthropic, true), &keys, &none)
                .err()
                .unwrap()
                .code,
            AppErrorCode::AiKeyMissing
        );
        let broken = MemoryKeys::broken();
        assert_eq!(
            p(&with(AiProviderKind::Anthropic, true), &broken, &none)
                .err()
                .unwrap()
                .code,
            AppErrorCode::KeychainUnavailable
        );
        assert_eq!(
            p(&with(AiProviderKind::ClaudeCli, true), &keys, &none)
                .err()
                .unwrap()
                .code,
            AppErrorCode::ToolMissing
        );
    }

    #[test]
    fn a_picture_only_comes_through_its_token() {
        let tokens = SlideTokens::default();
        let r = slide_response(&tokens, "/KNunbekannt");
        assert_eq!(r.status(), 404);
        assert!(r.body().is_empty());
        assert_eq!(r.headers()["x-content-type-options"], "nosniff");
        assert!(too_much(&"x".repeat(MAX_TEXT + 1)).is_err());
    }
}

#[cfg(test)]
mod command_rules {
    const SOURCES: [(&str, &str); 1] = [("commands.rs", include_str!("commands.rs"))];
    /// Commands that may run on the main thread (menu, window) – none so far.
    const MAIN_THREAD: [&str; 0] = [];

    /// The name of a synchronous command declared at `lines[i]`, if it is one.
    fn sync_command(lines: &[&str], i: usize) -> Option<String> {
        let attr = lines[i].trim();
        if !attr.starts_with("#[tauri::command") || attr.contains("(async") {
            return None;
        }
        // skip further attributes and doc comments between the attribute and the fn
        let decl = lines[i + 1..]
            .iter()
            .map(|l| l.trim())
            .find(|l| !l.starts_with("#[") && !l.starts_with("//") && !l.is_empty())?;
        let rest = decl
            .strip_prefix("pub(crate) ")
            .or_else(|| decl.strip_prefix("pub "))
            .unwrap_or(decl);
        if rest.starts_with("async fn ") {
            return None;
        }
        let rest = rest.strip_prefix("fn ")?;
        Some(
            rest.chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect(),
        )
    }

    #[test]
    fn no_command_runs_on_the_main_thread_unless_allowed() {
        let mut sync = Vec::new();
        for (file, src) in SOURCES {
            let lines: Vec<&str> = src.lines().collect();
            for i in 0..lines.len() {
                if let Some(name) = sync_command(&lines, i)
                    && !MAIN_THREAD.contains(&name.as_str())
                {
                    sync.push(format!("{file}: {name}"));
                }
            }
        }
        assert!(
            sync.is_empty(),
            "make these `async fn` or `#[tauri::command(async)]`: {sync:?}"
        );
    }

    /// The window must not be able to name the files that only a dialog of the system sets
    /// (`whisper.modelPath`): the command saves through the function that keeps them.
    #[test]
    fn the_settings_of_the_window_are_saved_without_its_paths() {
        let src = SOURCES[0].1;
        let at = src.find("pub async fn save_settings").unwrap();
        let body = &src[at..at + src[at..].find("\n}\n").unwrap()];
        assert!(body.contains("settings::save_from_window("), "{body}");
        assert!(!body.contains("settings::save("), "{body}");
    }

    #[test]
    fn the_rule_sees_every_command_file_and_every_spelling() {
        // further command files go to `src/commands/<area>.rs` and into SOURCES
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries {
                let name = format!("commands/{}", entry.unwrap().file_name().to_string_lossy());
                assert!(
                    SOURCES.iter().any(|(f, _)| *f == name),
                    "{name} is missing in SOURCES"
                );
            }
        }
        let lines = [
            "#[tauri::command(rename_all = \"snake_case\")]",
            "/// doc",
            "#[allow(clippy::x)]",
            "fn hidden<R: Runtime>() {}",
            "#[tauri::command(async)]",
            "pub fn fine() {}",
            "#[tauri::command]",
            "pub async fn also_fine() {}",
        ];
        assert_eq!(sync_command(&lines, 0).as_deref(), Some("hidden"));
        assert_eq!(sync_command(&lines, 4), None);
        assert_eq!(sync_command(&lines, 6), None);
    }
}
