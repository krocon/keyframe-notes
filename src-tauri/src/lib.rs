//! Keyframe Notes – the Rust side. Pure modules (no Tauri) hold the logic and are unit-tested;
//! `commands.rs` is the thin layer the window talks to. Rules: `CLAUDE.md` §4.

pub mod about;
pub mod ai;
pub mod commands;
pub mod disk_access;
pub mod edit;
pub mod error;
pub mod ffmpeg;
pub mod ffprobe;
pub mod fs_atomic;
pub mod jobs;
pub mod manifest;
pub mod navigation;
pub mod notes;
pub mod pipeline;
pub mod platform;
pub mod proc;
pub mod result;
pub mod secrets;
pub mod settings;
pub mod slides;
pub mod sources;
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
        // the window shows the app and nothing else, whatever is dropped on it or sends it away
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("stay")
                .on_navigation(|webview, url| {
                    let config = webview.app_handle().config();
                    let dev_url = config.build.dev_url.as_ref().filter(|_| tauri::is_dev());
                    navigation::stays_in_app(url, dev_url)
                })
                .build(),
        )
        // slide pictures: only through a token that `load_result` handed out
        .register_asynchronous_uri_scheme_protocol(result::SCHEME, |ctx, request, responder| {
            use std::sync::atomic::Ordering;
            let state = ctx.app_handle().state::<commands::AppState>();
            let reads = state.slide_reads.clone();
            if reads.fetch_add(1, Ordering::SeqCst) >= commands::MAX_SLIDE_READS {
                reads.fetch_sub(1, Ordering::SeqCst);
                responder.respond(commands::slide_busy_response());
                return;
            }
            let tokens = state.tokens.clone();
            let path = request.uri().path().to_owned();
            // reading a picture may take a moment: never on the main thread
            std::thread::spawn(move || {
                responder.respond(commands::slide_response(&tokens, &path));
                reads.fetch_sub(1, Ordering::SeqCst);
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::tool_status,
            commands::load_settings,
            commands::save_settings,
            commands::load_production_rules,
            commands::save_production_rules,
            commands::pick_target_dir,
            commands::pick_whisper_model,
            commands::pick_video_files,
            commands::clear_whisper_model,
            commands::check_rows,
            commands::parse_url_lines,
            commands::parse_dropped_links,
            commands::start_job,
            commands::cancel_job,
            commands::load_result,
            commands::read_artefact,
            commands::show_target_folder,
            commands::disk_access_status,
            commands::open_disk_access_settings,
            commands::set_slides_excluded,
            commands::rewrite_notes,
            commands::save_artefact,
            commands::release_artefact,
            commands::ai_key_status,
            commands::set_ai_key,
            commands::delete_ai_key,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Keyframe Notes")
        .run(|app, event| {
            // the window closes while a job runs: its programs end with it
            if let tauri::RunEvent::Exit = event {
                let jobs = app.state::<commands::AppState>().jobs.clone();
                jobs.cancel_all();
                let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
                while jobs.busy() && std::time::Instant::now() < until {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            }
        });
}
