//! The thin command layer: validate, hand blocking work to a worker, map errors. No logic
//! here – it lives in the pure modules. Commands are never synchronous: a synchronous command
//! runs on the main thread in Tauri 2 and freezes the window (test `command_rules`).

use crate::about::{self, AppInfo};
use crate::error::{AppError, AppErrorCode};
use crate::tools::{self, ToolSettings, ToolsReport};
use tauri::{AppHandle, Runtime};

pub(crate) async fn blocking<T: Send + 'static>(
    what: &str,
    f: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::new(AppErrorCode::Internal, format!("{what} failed: {e}"), None))?
}

/// Name, version and platform of the running app.
#[tauri::command]
pub async fn get_app_info<R: Runtime>(app: AppHandle<R>) -> Result<AppInfo, AppError> {
    let package = app.package_info();
    Ok(about::app_info(&package.name, &package.version.to_string()))
}

/// Looks for yt-dlp, ffmpeg and a JavaScript runtime and asks each for its version. Starts
/// only local programs with `--version`; nothing goes to the network.
#[tauri::command]
pub async fn tool_status() -> Result<ToolsReport, AppError> {
    blocking("Looking for the tools", || {
        let env = tools::env::tool_env();
        let dirs = tools::path_dirs(&env);
        Ok(tools::report(
            // the settings (`tools.*Path`) arrive with design 001
            &ToolSettings::default(),
            &dirs,
            &env,
            tools::today_days(),
        ))
    })
    .await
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
