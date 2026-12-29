//! Yagura (櫓, watchtower): one tray icon and one window over a folder of security evidence. The decisions live in
//! `yagura-core`; this crate reads the folder every minute, keeps Yagura's own settings and shows the result.
//! It never writes to the evidence folder. Only two things open a connection: `suite-updater`, and `translator` for the
//! German of public English texts.

mod commands;
mod handbook;
mod state;
mod translator;
mod tray;
mod window;

use tauri::RunEvent;

pub fn run() {
    tauri::Builder::default()
        // A second start (the Start menu entry) opens the window of the running Yagura.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| window::show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(suite_updater::init())
        .register_uri_scheme_protocol("handbook", |ctx, _request| handbook::serve(ctx.app_handle()))
        .setup(|app| state::setup(app.handle()))
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::settings_set,
            commands::pick_folder,
            commands::pick_pdf,
            commands::alerts_seen,
            commands::advisories_seen,
            commands::open_link,
            commands::open_proof,
            commands::update_now,
        ])
        .build(tauri::generate_context!())
        .expect("Yagura failed to start")
        .run(|_, event| {
            // A tray app stays when its window closes; only Quit (an explicit exit code) ends it.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
