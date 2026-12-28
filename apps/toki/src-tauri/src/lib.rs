//! Toki's window: Tauri commands over the rules in `toki-core`, the native pickers, and the
//! PDF report. The UI lives in `../src` (plain JS in WebView2).

mod commands;
mod files;
mod layout;
mod pdf;
mod report;
mod settings;
mod state;

use state::App;
use tauri::window::Color;
use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder};

const MAIN: &str = "main";

fn create_window(handle: &AppHandle) -> tauri::Result<()> {
    let theme = handle.state::<App>().settings().theme.clone();
    let (theme, background) = match theme.as_deref() {
        Some("dark") => (Some(Theme::Dark), Color(0x1e, 0x1f, 0x22, 0xff)),
        Some("light") => (Some(Theme::Light), Color(0xff, 0xff, 0xff, 0xff)),
        _ => (None, Color(0xff, 0xff, 0xff, 0xff)),
    };
    WebviewWindowBuilder::new(handle, MAIN, WebviewUrl::App("index.html".into()))
        .title("Toki")
        .inner_size(1180.0, 800.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .decorations(false)
        .visible(false) // the page shows the window once it has painted
        .theme(theme)
        .background_color(background)
        .on_navigation(|url| url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost"))
        .build()?;
    Ok(())
}

pub fn run() {
    suite_i18n::follow_windows(include_str!("../../de.json"));
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window(MAIN) {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(suite_updater::init())
        .setup(|app| {
            let config = app.path().app_config_dir()?;
            app.manage(App::start(&config));
            create_window(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::theme_set,
            commands::company_set,
            commands::customer_save,
            commands::project_save,
            commands::customer_delete,
            commands::project_delete,
            commands::day_get,
            commands::entry_set,
            commands::tasks_suggest,
            commands::week_get,
            commands::month_get,
            files::pick_image,
            files::pick_folder,
            files::data_file_open,
            files::data_file_move,
            report::report_make,
        ])
        .run(tauri::generate_context!())
        .expect("Toki failed to start");
}
