//! Where the Kumo panel docks: the top of the work area of the monitor under the mouse.

use crate::ichi::Rect;
use std::sync::Mutex;

/// The panel's share of the work area's height.
const HEIGHT: f64 = 0.55;

pub fn dock(work: Rect) -> Rect {
    let height = (f64::from(work.height()) * HEIGHT).round() as i32;
    Rect {
        bottom: work.top + height,
        ..work
    }
}

/// Finds the panel window, or builds it when there is none (`kumo::toggle`). Tauri looks a label up
/// before building but registers the window only after, so without `once` two opens at once (hotkey,
/// tray, pop-up while WebView2 starts) build two windows and orphan the first.
pub fn get_or_build<W, E>(once: &Mutex<()>, get: impl FnOnce() -> Option<W>, build: impl FnOnce() -> Result<W, E>) -> Result<W, E> {
    let _only_one = once.lock().unwrap_or_else(|e| e.into_inner());
    match get() {
        Some(w) => Ok(w),
        None => build(),
    }
}
