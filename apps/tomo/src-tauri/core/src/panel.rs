//! Windows opened from more than one place (hotkey, tray, pop-up) are built once.

use std::sync::Mutex;

/// Finds a window, or builds it when there is none. Tauri looks a label up
/// before building but registers the window only after, so without `once` two opens at once (hotkey,
/// tray, pop-up while WebView2 starts) build two windows and orphan the first.
pub fn get_or_build<W, E>(once: &Mutex<()>, get: impl FnOnce() -> Option<W>, build: impl FnOnce() -> Result<W, E>) -> Result<W, E> {
    let _only_one = once.lock().unwrap_or_else(|e| e.into_inner());
    match get() {
        Some(w) => Ok(w),
        None => build(),
    }
}
