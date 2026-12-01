//! Keyframe Notes – the Rust side. Pure modules (no Tauri) hold the logic and are unit-tested;
//! `commands.rs` is the thin layer the window talks to. Rules: `CLAUDE.md` §4.

pub mod about;
pub mod ai;
pub mod commands;
pub mod error;
pub mod ffmpeg;
pub mod fs_atomic;
pub mod jobs;
pub mod manifest;
pub mod notes;
pub mod pipeline;
pub mod platform;
pub mod proc;
pub mod result;
pub mod secrets;
pub mod settings;
pub mod slides;
pub mod target;
pub mod text;
pub mod time;
pub mod tools;
pub mod transcript;
pub mod urls;
pub mod ytdlp;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::Manager;
    tauri::Builder::default()
        .manage(commands::AppState::default())
        // slide pictures: only through a token that `load_result` handed out
        .register_asynchronous_uri_scheme_protocol(result::SCHEME, |ctx, request, responder| {
            let tokens = ctx
                .app_handle()
                .state::<commands::AppState>()
                .tokens
                .clone();
            let path = request.uri().path().to_owned();
            // reading a picture may take a moment: never on the main thread
            std::thread::spawn(move || responder.respond(commands::slide_response(&tokens, &path)));
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::tool_status,
            commands::load_settings,
            commands::save_settings,
            commands::load_production_rules,
            commands::save_production_rules,
            commands::pick_target_dir,
            commands::check_rows,
            commands::parse_url_lines,
            commands::start_job,
            commands::cancel_job,
            commands::load_result,
            commands::read_artefact,
            commands::show_target_folder,
            commands::ai_key_status,
            commands::set_ai_key,
            commands::delete_ai_key,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Keyframe Notes");
}
