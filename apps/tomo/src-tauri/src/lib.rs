//! Tomo (友, "companion"): one tray app for Shizuka (fans and power), Kanade (sound), Ichi (window
//! placement) and Klaus (the Claude Code panel). The decisions live in `tomo-core`; this crate reads
//! Windows and carries them out. Every section starts off (test mode) until switched on in the pop-up.

mod commands;
mod hotkeys;
mod ichi;
mod kanade;
mod klaus;
mod log;
mod popup;
mod shizuka;
mod state;
mod tray;
mod tray_icon;
mod tray_look;
mod win;

use tauri::RunEvent;

pub fn run() {
    tauri::Builder::default()
        // A second start (the Start menu entry) opens the pop-up of the running Tomo.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| popup::show(app)))
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(hotkeys::on_shortcut).build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(suite_updater::init())
        .setup(|app| state::setup(app.handle()))
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::section_set,
            commands::shizuka_send,
            commands::shizuka_question,
            commands::kanade_next,
            commands::kanade_pick,
            commands::kanade_mute,
            commands::quit,
            klaus::commands::panel_start,
            klaus::commands::panel_write,
            klaus::commands::panel_resize,
            klaus::commands::panel_stop,
            klaus::commands::panel_toggle,
            klaus::commands::panel_restart,
            klaus::commands::open_link,
        ])
        .build(tauri::generate_context!())
        .expect("Tomo failed to start")
        .run(|_, event| {
            // A tray app stays when its last window closes; only Quit (an explicit exit code) ends it.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
