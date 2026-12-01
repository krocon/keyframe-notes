//! `settings.json` in the configuration folder of the app (schema v1) and the production
//! rules next to it (`production-rules.md`). Reading is forgiving and hostile at once: a
//! section that does not fit falls back to its defaults and is named, every value is pulled
//! into its range, a file of a newer version is not overwritten.
//! The mechanism follows Files and Folders (`settings.rs`), the schema is our own.

use crate::error::{AppError, AppErrorCode};
use crate::fs_atomic::write_atomic;
use crate::slides::SlideParams;
use crate::text::clean_block;
use crate::tools::ToolSettings;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::path::Path;

pub const FILE_NAME: &str = "settings.json";
pub const RULES_FILE: &str = "production-rules.md";
pub const VERSION: u32 = 1;
pub const MAX_BYTES: u64 = 256 * 1024;
pub const MAX_RULES_BYTES: usize = 64 * 1024;
pub const MAX_PATH: usize = 4096;
pub const HEIGHTS: [u32; 5] = [2160, 1440, 1080, 720, 480];
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
/// What "what is sent where" says today. A consent given for an older text does not count:
/// since version 2 every slide goes to the provider as a small picture, and the Claude CLI
/// gets pictures too (design 005).
pub const CONSENT_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiProviderKind {
    /// Only the request files are written.
    #[default]
    Off,
    Anthropic,
    ClaudeCli,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiLanguage {
    /// The language of the video.
    #[default]
    Video,
    De,
    En,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UiLanguage {
    #[default]
    System,
    En,
    De,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TargetSettings {
    /// The TARGET folder chosen last (an absolute path, or empty).
    pub dir: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolPaths {
    /// Absolute paths; empty = search.
    pub yt_dlp_path: String,
    pub ffmpeg_path: String,
    pub js_runtime_path: String,
    /// `whisper-cli` of whisper.cpp – optional.
    pub whisper_path: String,
}

/// The local speech recogniser.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WhisperSettings {
    /// The model file (an absolute path, or empty). Only ever set by the file dialog in Rust
    /// ([`set_whisper_model`]) – what the window sends for it is ignored.
    pub model_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DownloadSettings {
    pub max_height: u32,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        DownloadSettings { max_height: 1080 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    pub provider: AiProviderKind,
    pub model: String,
    pub language: AiLanguage,
    /// Send up to eight slides along (provider `anthropic` only).
    pub images: bool,
    /// Let another model answer when the chosen one declines (a beta of the API).
    pub fallbacks: bool,
    /// The providers for which "what is sent where" was confirmed.
    pub consent: Vec<AiProviderKind>,
    /// The version of that text the user confirmed ([`CONSENT_VERSION`]).
    pub consent_version: u32,
    /// Whether that text said that slides are sent as pictures (`images` was on).
    pub consent_images: bool,
}

impl AiSettings {
    /// Whether the user confirmed what is sent to `provider` today: the text of today, and
    /// with the pictures if pictures are sent.
    pub fn confirmed(&self, provider: AiProviderKind) -> bool {
        self.consent.contains(&provider) && self.consent_covers()
    }

    /// Whether the consent that is stored is one to what would be sent now.
    fn consent_covers(&self) -> bool {
        self.consent_version == CONSENT_VERSION && (!self.images || self.consent_images)
    }
}

impl Default for AiSettings {
    fn default() -> Self {
        AiSettings {
            provider: AiProviderKind::Off,
            model: DEFAULT_MODEL.to_string(),
            language: AiLanguage::Video,
            images: true,
            fallbacks: true,
            consent: Vec::new(),
            consent_version: 0,
            consent_images: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiSettings {
    pub language: UiLanguage,
}

/// Keep in sync with `Settings` in `src/app/core/settings/settings.models.ts`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub target: TargetSettings,
    pub tools: ToolPaths,
    pub download: DownloadSettings,
    pub slides: SlideParams,
    pub whisper: WhisperSettings,
    pub ai: AiSettings,
    pub ui: UiSettings,
}

/// What the window gets: the settings and what was wrong with the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsFile {
    pub settings: Settings,
    /// `invalid` (no JSON), `tooLarge`, `newer`, or the name of a section that was reset.
    pub problems: Vec<String>,
}

fn clean_path(s: &str) -> String {
    let t = s.trim();
    if t.len() <= MAX_PATH && !t.chars().any(char::is_control) {
        t.to_string()
    } else {
        String::new()
    }
}

pub fn valid_model(model: &str) -> bool {
    (1..=64).contains(&model.len())
        && model
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
        && model.as_bytes()[0].is_ascii_lowercase()
}

impl Settings {
    /// Every value in its range.
    pub fn sanitized(mut self) -> Self {
        self.target.dir = clean_path(&self.target.dir);
        self.tools.yt_dlp_path = clean_path(&self.tools.yt_dlp_path);
        self.tools.ffmpeg_path = clean_path(&self.tools.ffmpeg_path);
        self.tools.js_runtime_path = clean_path(&self.tools.js_runtime_path);
        self.tools.whisper_path = clean_path(&self.tools.whisper_path);
        self.whisper.model_path = clean_path(&self.whisper.model_path);
        if !HEIGHTS.contains(&self.download.max_height) {
            self.download.max_height = DownloadSettings::default().max_height;
        }
        self.slides = self.slides.sanitized();
        if !valid_model(&self.ai.model) {
            self.ai.model = DEFAULT_MODEL.to_string();
        }
        // a consent to an older text is none, and one to "text only" is none once pictures
        // are sent: the user is asked again
        if !self.ai.consent_covers() {
            self.ai.consent.clear();
            self.ai.consent_images = false;
        }
        let mut consent = Vec::new();
        for p in std::mem::take(&mut self.ai.consent) {
            if p != AiProviderKind::Off && !consent.contains(&p) {
                consent.push(p);
            }
        }
        self.ai.consent = consent;
        self
    }

    pub fn tool_settings(&self) -> ToolSettings {
        ToolSettings {
            yt_dlp: self.tools.yt_dlp_path.clone(),
            ffmpeg: self.tools.ffmpeg_path.clone(),
            js_runtime: self.tools.js_runtime_path.clone(),
            whisper: self.tools.whisper_path.clone(),
        }
    }
}

fn read_bounded(file: &Path, max: u64) -> std::io::Result<Option<Vec<u8>>> {
    let f = match std::fs::File::open(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Some(Vec::new())),
        Err(e) => return Err(e),
        Ok(f) => f,
    };
    let mut bytes = Vec::new();
    f.take(max + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= max).then_some(bytes))
}

fn section<T: Default + serde::de::DeserializeOwned>(
    root: &Value,
    name: &str,
    problems: &mut Vec<String>,
) -> T {
    match root.get(name) {
        None | Some(Value::Null) => T::default(),
        Some(v) => serde_json::from_value(v.clone()).unwrap_or_else(|_| {
            problems.push(name.to_string());
            T::default()
        }),
    }
}

/// The settings of the folder `config`. Never fails: what cannot be read is the default.
pub fn load(config: &Path) -> SettingsFile {
    let problem = |p: &str| SettingsFile {
        settings: Settings::default(),
        problems: vec![p.to_string()],
    };
    let bytes = match read_bounded(&config.join(FILE_NAME), MAX_BYTES) {
        Ok(Some(b)) if b.is_empty() => return SettingsFile::default(),
        Ok(Some(b)) => b,
        Ok(None) => return problem("tooLarge"),
        Err(_) => return problem("invalid"),
    };
    let Ok(root) = serde_json::from_slice::<Value>(&bytes) else {
        return problem("invalid");
    };
    if root.get("version").and_then(Value::as_u64).unwrap_or(0) > u64::from(VERSION) {
        return problem("newer");
    }
    let inner = root.get("settings").cloned().unwrap_or(Value::Null);
    let mut problems = Vec::new();
    let settings = Settings {
        target: section(&inner, "target", &mut problems),
        tools: section(&inner, "tools", &mut problems),
        download: section(&inner, "download", &mut problems),
        slides: section(&inner, "slides", &mut problems),
        whisper: section(&inner, "whisper", &mut problems),
        ai: section(&inner, "ai", &mut problems),
        ui: section(&inner, "ui", &mut problems),
    }
    .sanitized();
    SettingsFile { settings, problems }
}

fn invalid(message: &str, file: &Path) -> AppError {
    AppError::new(AppErrorCode::InvalidSettings, message, Some(file))
}

/// Writes the settings (sanitized). A file of a newer version is left alone.
pub fn save(config: &Path, settings: &Settings) -> Result<Settings, AppError> {
    let file = config.join(FILE_NAME);
    if load(config).problems.iter().any(|p| p == "newer") {
        return Err(invalid(
            "The settings were written by a newer version",
            &file,
        ));
    }
    let clean = settings.clone().sanitized();
    let mut bytes =
        serde_json::to_vec_pretty(&serde_json::json!({ "version": VERSION, "settings": clean }))
            .map_err(|e| AppError::new(AppErrorCode::Internal, e.to_string(), Some(&file)))?;
    bytes.push(b'\n');
    write_atomic(&file, &bytes).map_err(|e| AppError::from_io(&e, &file))?;
    Ok(clean)
}

/// Saves what the settings dialog sends. Paths that only a dialog of the system may set
/// (`whisper.modelPath`) keep the value of the file – the window cannot name them.
pub fn save_from_window(config: &Path, settings: &Settings) -> Result<Settings, AppError> {
    let mut next = settings.clone();
    next.whisper.model_path = load(config).settings.whisper.model_path;
    save(config, &next)
}

/// Remembers the model file the user chose in the dialog (empty = none). A path that cannot
/// be stored exactly as it is (a control character, blanks at its ends, too long) is refused –
/// never silently another path.
pub fn set_whisper_model(config: &Path, path: &str) -> Result<Settings, AppError> {
    if clean_path(path) != path {
        return Err(invalid(
            "This path cannot be stored",
            &config.join(FILE_NAME),
        ));
    }
    let mut next = load(config).settings;
    next.whisper.model_path = path.to_string();
    save(config, &next)
}

/// The production rules: free Markdown that is appended to every remake prompt word for
/// word. Empty when there is no file.
pub fn load_rules(config: &Path) -> Result<String, AppError> {
    let file = config.join(RULES_FILE);
    let bytes = read_bounded(&file, MAX_RULES_BYTES as u64)
        .map_err(|e| AppError::from_io(&e, &file))?
        .ok_or_else(|| invalid("The production rules are too large", &file))?;
    String::from_utf8(bytes).map_err(|_| invalid("The production rules are no text", &file))
}

pub fn save_rules(config: &Path, text: &str) -> Result<(), AppError> {
    let file = config.join(RULES_FILE);
    let clean = clean_block(text, MAX_RULES_BYTES)
        .ok_or_else(|| invalid("The production rules are too large", &file))?;
    write_atomic(&file, clean.as_bytes()).map_err(|e| AppError::from_io(&e, &file))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn defaults_without_a_file_and_a_round_trip() {
        let d = tempdir().unwrap();
        let f = load(d.path());
        assert_eq!(f, SettingsFile::default());
        assert_eq!(f.settings.ai.provider, AiProviderKind::Off);
        assert_eq!(f.settings.ai.model, "claude-opus-5-5");
        assert_eq!(f.settings.download.max_height, 1080);
        assert!(f.settings.ai.images && f.settings.ai.fallbacks);
        let mut s = f.settings;
        s.target.dir = "/Users/ü/ideen".into();
        s.ai.provider = AiProviderKind::ClaudeCli;
        s.ai.consent = vec![AiProviderKind::ClaudeCli];
        s.ai.consent_images = true;
        s.tools.ffmpeg_path = "  /opt/ffmpeg  ".into();
        let saved = save(d.path(), &s).unwrap();
        assert_eq!(saved.tools.ffmpeg_path, "/opt/ffmpeg");
        let back = load(d.path());
        assert_eq!(back.settings, saved);
        assert!(back.problems.is_empty());
        assert_eq!(back.settings.tool_settings().ffmpeg, "/opt/ffmpeg");
        let json: Value =
            serde_json::from_slice(&std::fs::read(d.path().join(FILE_NAME)).unwrap()).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["settings"]["ai"]["provider"], "claudeCli");
        assert_eq!(json["settings"]["slides"]["changeThreshold"], 10.0);
        assert_eq!(json["settings"]["tools"]["ytDlpPath"], "");
    }

    #[test]
    fn a_broken_section_falls_back_alone_and_values_are_pulled_into_range() {
        let d = tempdir().unwrap();
        std::fs::write(
            d.path().join(FILE_NAME),
            r#"{"version":1,"settings":{
                "target":{"dir":"/t","unknown":1},
                "tools":"oops",
                "download":{"maxHeight":999},
                "slides":{"changeThreshold":500,"max":0},
                "ai":{"provider":"anthropic","model":"../../etc","consent":["off","anthropic","anthropic"],"consentVersion":2,"consentImages":true},
                "ui":{"language":"klingon"},
                "future":{}}}"#,
        )
        .unwrap();
        let f = load(d.path());
        assert_eq!(f.problems, ["tools", "ui"]);
        assert_eq!(f.settings.target.dir, "/t");
        assert_eq!(f.settings.tools, ToolPaths::default());
        assert_eq!(f.settings.download.max_height, 1080);
        assert_eq!(f.settings.slides.change_threshold, 60.0);
        assert_eq!(f.settings.slides.max, 1);
        assert_eq!(
            f.settings.slides.min_dwell_seconds, 2.0,
            "a missing value is its default"
        );
        assert_eq!(f.settings.ai.provider, AiProviderKind::Anthropic);
        assert_eq!(f.settings.ai.model, DEFAULT_MODEL);
        assert_eq!(f.settings.ai.consent, [AiProviderKind::Anthropic]);
        assert_eq!(f.settings.ui.language, UiLanguage::System);
    }

    #[test]
    fn the_window_cannot_name_the_model_file() {
        let d = tempdir().unwrap();
        // the dialog in Rust sets it
        let s = set_whisper_model(d.path(), "/modelle/ggml-base ü.bin").unwrap();
        assert_eq!(s.whisper.model_path, "/modelle/ggml-base ü.bin");
        // the settings dialog saves everything else – and its idea of the model path is ignored
        let mut from_window = s.clone();
        from_window.whisper.model_path = "/etc/passwd".into();
        from_window.tools.whisper_path = " /opt/whisper-cli ".into();
        from_window.download.max_height = 720;
        let saved = save_from_window(d.path(), &from_window).unwrap();
        assert_eq!(saved.whisper.model_path, "/modelle/ggml-base ü.bin");
        assert_eq!(saved.tools.whisper_path, "/opt/whisper-cli");
        assert_eq!(saved.download.max_height, 720);
        assert_eq!(load(d.path()).settings, saved);
        assert_eq!(saved.tool_settings().whisper, "/opt/whisper-cli");
        // "remove" empties it
        assert_eq!(
            set_whisper_model(d.path(), "").unwrap().whisper.model_path,
            ""
        );
        // a path that cannot be stored as it is (a line break, blanks at the edge) is refused –
        // never silently another path, or none
        set_whisper_model(d.path(), "/modelle/a.bin").unwrap();
        for odd in ["/a\nb.bin", " /modelle/b.bin", "/modelle/b.bin "] {
            assert_eq!(
                set_whisper_model(d.path(), odd).unwrap_err().code,
                AppErrorCode::InvalidSettings,
                "{odd:?}"
            );
        }
        assert_eq!(load(d.path()).settings.whisper.model_path, "/modelle/a.bin");
        set_whisper_model(d.path(), "").unwrap();
        // a file written before this setting existed
        std::fs::write(
            d.path().join(FILE_NAME),
            r#"{"version":1,"settings":{"tools":{"ffmpegPath":"/f"}}}"#,
        )
        .unwrap();
        let f = load(d.path());
        assert!(f.problems.is_empty());
        assert_eq!(f.settings.whisper, WhisperSettings::default());
        assert_eq!(f.settings.tools.whisper_path, "");
    }

    #[test]
    fn a_consent_to_an_older_text_does_not_count() {
        let d = tempdir().unwrap();
        // as version 0.1 of the app wrote it: confirmed, but for "text and up to eight slides"
        std::fs::write(
            d.path().join(FILE_NAME),
            r#"{"version":1,"settings":{"ai":{"provider":"claudeCli","consent":["claudeCli","anthropic"]}}}"#,
        )
        .unwrap();
        let f = load(d.path());
        assert!(f.problems.is_empty());
        assert_eq!(f.settings.ai.provider, AiProviderKind::ClaudeCli);
        assert!(f.settings.ai.consent.is_empty(), "the user is asked again");
        // confirmed for the text of today
        let mut s = f.settings;
        s.ai.consent = vec![AiProviderKind::ClaudeCli];
        s.ai.consent_version = CONSENT_VERSION;
        s.ai.consent_images = true;
        let saved = save(d.path(), &s).unwrap();
        assert_eq!(saved.ai.consent, [AiProviderKind::ClaudeCli]);
        assert_eq!(
            load(d.path()).settings.ai.consent,
            [AiProviderKind::ClaudeCli]
        );
        // a window that sends a consent without the version it is for gets none
        s.ai.consent_version = 1;
        assert!(save(d.path(), &s).unwrap().ai.consent.is_empty());
    }

    /// Review 005: a yes to "the transcript" is no yes to "the transcript and the slides".
    #[test]
    fn a_consent_without_pictures_does_not_cover_pictures() {
        let d = tempdir().unwrap();
        let cli = AiProviderKind::ClaudeCli;
        let mut s = Settings::default();
        s.ai.provider = cli;
        s.ai.images = false;
        s.ai.consent = vec![cli];
        s.ai.consent_version = CONSENT_VERSION;
        let saved = save(d.path(), &s).unwrap();
        assert!(saved.ai.confirmed(cli), "nothing but text is sent");
        // the pictures are switched on later: the dialog never said so
        let mut on = saved.clone();
        on.ai.images = true;
        assert!(!on.ai.confirmed(cli));
        let saved = save(d.path(), &on).unwrap();
        assert!(saved.ai.consent.is_empty(), "the user is asked again");
        assert!(!load(d.path()).settings.ai.confirmed(cli));
        // confirmed with pictures: switching them off and on again asks nobody
        let mut with = saved;
        with.ai.consent = vec![cli];
        with.ai.consent_images = true;
        let mut off = save(d.path(), &with).unwrap();
        assert!(off.ai.confirmed(cli));
        off.ai.images = false;
        let mut back = save(d.path(), &off).unwrap();
        assert!(back.ai.confirmed(cli));
        back.ai.images = true;
        assert!(save(d.path(), &back).unwrap().ai.confirmed(cli));
    }

    #[test]
    fn unreadable_files() {
        let d = tempdir().unwrap();
        let file = d.path().join(FILE_NAME);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(load(d.path()).problems, ["invalid"]);
        std::fs::write(&file, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert_eq!(load(d.path()).problems, ["tooLarge"]);
        std::fs::write(
            &file,
            r#"{"version":2,"settings":{"ai":{"provider":"anthropic"}}}"#,
        )
        .unwrap();
        let f = load(d.path());
        assert_eq!(f.problems, ["newer"]);
        assert_eq!(f.settings, Settings::default());
        // a newer file is never overwritten
        assert_eq!(
            save(d.path(), &Settings::default()).unwrap_err().code,
            AppErrorCode::InvalidSettings
        );
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("\"version\":2")
        );
        std::fs::write(&file, "[]").unwrap();
        assert_eq!(load(d.path()), SettingsFile::default());
    }

    #[test]
    fn model_names_and_paths() {
        for ok in [
            "claude-opus-5-5",
            "claude-haiku-4-5-20251001",
            "claude-fable-5.2",
        ] {
            assert!(valid_model(ok), "{ok}");
        }
        for bad in [
            "",
            "Claude",
            "-x",
            "a b",
            "a/b",
            "claude_opus",
            &"a".repeat(65),
        ] {
            assert!(!valid_model(bad), "{bad}");
        }
        assert_eq!(clean_path("/a\n/b"), "");
        assert_eq!(clean_path(&"a".repeat(MAX_PATH + 1)), "");
    }

    #[test]
    fn the_production_rules_are_kept_word_for_word() {
        let d = tempdir().unwrap();
        assert_eq!(load_rules(d.path()).unwrap(), "");
        let text = "# Regeln\n\n- Du-Anrede\n- **Keine** Emojis 🙂\n\tTab bleibt\n";
        save_rules(d.path(), text).unwrap();
        assert_eq!(load_rules(d.path()).unwrap(), text);
        save_rules(d.path(), "a\r\nb\u{0007}").unwrap();
        assert_eq!(load_rules(d.path()).unwrap(), "a\nb");
        let big = "x".repeat(MAX_RULES_BYTES + 1);
        assert_eq!(
            save_rules(d.path(), &big).unwrap_err().code,
            AppErrorCode::InvalidSettings
        );
        std::fs::write(d.path().join(RULES_FILE), &big).unwrap();
        assert_eq!(
            load_rules(d.path()).unwrap_err().code,
            AppErrorCode::InvalidSettings
        );
        std::fs::write(d.path().join(RULES_FILE), [0xff, 0xfe]).unwrap();
        assert_eq!(
            load_rules(d.path()).unwrap_err().code,
            AppErrorCode::InvalidSettings
        );
    }
}
