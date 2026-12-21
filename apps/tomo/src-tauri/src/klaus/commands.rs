//! The panel's calls: start, type into, resize and restart Claude Code.

use super::{command, home, pty, toggle, LABEL};
use crate::state::{lock, Tomo};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

/// Starts Claude Code; a running session ends first.
#[tauri::command]
pub fn panel_start(handle: AppHandle, tomo: State<Tomo>, id: u32, cols: u16, rows: u16) -> Res<()> {
    let mut slot = lock(&tomo.klaus.session);
    *slot = None;
    *slot = Some(pty::start(&handle, id, &home(), command(), cols, rows)?);
    Ok(())
}

#[tauri::command]
pub fn panel_write(tomo: State<Tomo>, data: String) -> Res<()> {
    lock(&tomo.klaus.session).as_mut().map_or(Ok(()), |s| s.write(&data).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn panel_resize(tomo: State<Tomo>, cols: u16, rows: u16) -> Res<()> {
    lock(&tomo.klaus.session).as_ref().map_or(Ok(()), |s| s.resize(cols, rows))
}

#[tauri::command]
pub fn panel_stop(tomo: State<Tomo>) {
    *lock(&tomo.klaus.session) = None;
}

#[tauri::command]
pub fn panel_toggle(handle: AppHandle) {
    toggle(&handle);
}

/// "Restart Claude": the panel starts a fresh session.
#[tauri::command]
pub fn panel_restart(handle: AppHandle) {
    match handle.get_webview_window(LABEL) {
        Some(w) => {
            let _ = w.emit_to(LABEL, "panel:restart", ());
            if !w.is_visible().unwrap_or(false) {
                toggle(&handle);
            }
        }
        None => toggle(&handle), // its first start is a fresh session anyway
    }
}

/// Web links in the terminal open in the browser; nothing else is opened.
#[tauri::command]
pub fn open_link(handle: AppHandle, url: String) -> Res<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only web links open".into());
    }
    handle.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}
