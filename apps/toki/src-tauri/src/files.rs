//! Native pickers, and choosing where the data file lives.

use crate::state::{App, Res};
use std::path::PathBuf;
use suite_i18n::tr;
use tauri::{State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};

fn dialog(window: &WebviewWindow) -> FileDialogBuilder<tauri::Wry> {
    window.dialog().file().set_parent(window)
}

fn path_of(file: Option<tauri_plugin_dialog::FilePath>) -> Option<PathBuf> {
    file.and_then(|f| f.into_path().ok())
}

// Pickers are async commands: a sync command runs on the main thread, which the dialog needs.

#[tauri::command]
pub async fn pick_image(window: WebviewWindow) -> Option<String> {
    let file = dialog(&window).add_filter(tr!("Image"), &["png", "jpg", "jpeg"]).blocking_pick_file();
    path_of(file).map(|p| p.display().to_string())
}

#[tauri::command]
pub async fn pick_folder(window: WebviewWindow) -> Option<String> {
    path_of(dialog(&window).blocking_pick_folder()).map(|p| p.display().to_string())
}

/// Opens another, existing data file. `None` when the user cancelled.
#[tauri::command]
pub async fn data_file_open(window: WebviewWindow, app: State<'_, App>) -> Res<Option<String>> {
    let Some(path) = path_of(dialog(&window).add_filter(tr!("Toki data"), &["sqlite"]).blocking_pick_file()) else {
        return Ok(None);
    };
    app.use_data_file(&path)?;
    Ok(Some(path.display().to_string()))
}

/// Copies the data to a new file and uses that from now on, for example in a sync folder.
#[tauri::command]
pub async fn data_file_move(window: WebviewWindow, app: State<'_, App>) -> Res<Option<String>> {
    let picked = dialog(&window)
        .add_filter(tr!("Toki data"), &["sqlite"])
        .set_file_name("toki.sqlite")
        .blocking_save_file();
    let Some(path) = path_of(picked) else {
        return Ok(None);
    };
    app.with(|s| s.copy_to(&path))?;
    app.use_data_file(&path)?;
    Ok(Some(path.display().to_string()))
}
