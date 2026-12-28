//! Tomo (友, "companion"): one tray app for Shizuka (fans and power), Kanade (sound), Ichi (window
//! placement), Kumo (the Claude Code panel), Saga (PDF search with Claude), Fumi (mail sorting) and Hako (clipboard history). The decisions live in
//! `tomo-core`; this crate reads Windows and carries them out. Every section starts off (test mode) until switched on in the pop-up.

mod commands;
mod fumi;
mod hako;
mod hotkeys;
mod ichi;
mod kanade;
mod kumo;
mod log;
mod popup;
mod saga;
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
            commands::update_now,
            commands::quit,
            kumo::commands::panel_start,
            kumo::commands::panel_write,
            kumo::commands::panel_resize,
            kumo::commands::panel_stop,
            kumo::commands::panel_toggle,
            kumo::commands::panel_restart,
            kumo::commands::open_link,
            saga::commands::saga_overview,
            saga::commands::saga_find,
            saga::commands::saga_answer,
            saga::commands::saga_open,
            saga::commands::saga_settings_set,
            saga::commands::saga_key_set,
            saga::commands::saga_key_forget,
            saga::commands::saga_reindex,
            saga::commands::saga_toggle,
            fumi::commands::fumi_overview,
            fumi::commands::fumi_settings_set,
            fumi::commands::fumi_run,
            fumi::commands::fumi_load_logins,
            fumi::commands::fumi_forget_logins,
            hako::commands::hako_overview,
            hako::commands::hako_list,
            hako::commands::hako_paste,
            hako::commands::hako_pin,
            hako::commands::hako_delete,
            hako::commands::hako_clear,
            hako::commands::hako_settings_set,
            hako::commands::hako_toggle,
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
