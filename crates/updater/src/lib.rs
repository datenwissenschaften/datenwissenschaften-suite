//! Quiet self-update shared by the suite's apps.
//!
//! At start the app looks for a newer signed release (endpoint and public key in the app's
//! `tauri.conf.json` under `plugins.updater`) and downloads it in the background. The installer only
//! runs once the app exits, after every window has closed through its own unsaved-changes check, so
//! an update never interrupts work. Debug builds never update, so `tauri dev` can't replace the
//! installed app.

use std::sync::Mutex;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, RunEvent, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

/// A downloaded, signature-checked update waiting for the app to exit.
#[derive(Default)]
struct Pending(Mutex<Option<(Update, Vec<u8>)>>);

/// The plugin to register on each app's builder, after Tauri's own updater plugin (which reads the
/// config): `.plugin(tauri_plugin_updater::Builder::new().build()).plugin(suite_updater::init())`.
/// Registering that plugin from in here instead deadlocks the app at start.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("suite-updater")
        .setup(|app, _| {
            app.manage(Pending::default());
            if !cfg!(debug_assertions) {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = download(&app).await {
                        eprintln!("update check failed: {e}");
                    }
                });
            }
            Ok(())
        })
        .on_event(|app, event| {
            if matches!(event, RunEvent::Exit) {
                install(app);
            }
        })
        .build()
}

// shortcut: checks once per start; a long-running instance only updates after a restart.
async fn download<R: Runtime>(app: &AppHandle<R>) -> tauri_plugin_updater::Result<()> {
    // The user closed the app, so it stays closed after the install.
    let Some(update) = app.updater_builder().restart_after_install(false).build()?.check().await? else {
        return Ok(());
    };
    let bytes = update.download(|_, _| {}, || {}).await?;
    *app.state::<Pending>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some((update, bytes));
    Ok(())
}

/// Runs the downloaded installer (quietly, see `plugins.updater.windows.installMode`); it replaces the
/// app while this process ends. A failed install keeps the current version and tries again next start.
fn install<R: Runtime>(app: &AppHandle<R>) {
    let pending = app.state::<Pending>().0.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((update, bytes)) = pending {
        if let Err(e) = update.install(bytes) {
            eprintln!("update install failed: {e}");
        }
    }
}
