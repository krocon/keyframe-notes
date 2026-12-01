//! Keyframe Notes – the Rust side. Pure modules (no Tauri) hold the logic and are unit-tested;
//! `commands.rs` is the thin layer the window talks to. Rules: `CLAUDE.md` §4.

pub mod about;
pub mod commands;
pub mod error;
pub mod platform;
pub mod tools;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::tool_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Keyframe Notes");
}
