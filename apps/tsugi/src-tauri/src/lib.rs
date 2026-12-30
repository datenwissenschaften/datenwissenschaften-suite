//! Tsugi (次, next): a todo board over a folder with one Markdown file per todo. The rules live in `tsugi-core`; this
//! crate watches the folder, shows the board, answers Flow Launcher and has Claude word quick notes (`wording`). Only
//! that and the updater open a connection.

mod commands;
mod flow;
mod state;
mod tray;
mod window;
mod wording;

pub use flow::answer as flow;
use tauri::RunEvent;

pub fn run() {
    tauri::Builder::default()
        // A second start (the Start menu entry) opens the window of the running Tsugi.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| window::show(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(suite_updater::init())
        .setup(|app| state::setup(app.handle()))
        .invoke_handler(tauri::generate_handler![
            commands::board,
            commands::add,
            commands::save,
            commands::pick_folder,
            commands::set_clients,
            commands::update_now,
        ])
        .build(tauri::generate_context!())
        .expect("Tsugi failed to start")
        .run(|_, event| {
            // A tray app stays when its window closes; only Quit (an explicit exit code) ends it.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
