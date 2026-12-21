//! The occasional "How is it?" question: a small window in the corner for 30 s.

use crate::state::{lock, Tomo};
use crate::{log, win};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindowBuilder};
use tomo_core::shizuka::control::Question;

const LABEL: &str = "ask";
const MARGIN: i32 = 24;

/// Call from a thread other than the main one: building a window there would hang Tomo.
pub fn show(handle: &AppHandle, question: Question) {
    *lock(&handle.state::<Tomo>().shizuka.question) = Some(question);
    if let Some(w) = handle.get_webview_window(LABEL) {
        let _ = w.eval("location.reload()");
        return;
    }
    let built = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App("ask.html".into()))
        .title("Tomo")
        .inner_size(340.0, 150.0)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        .build();
    let window = match built {
        Ok(w) => w,
        Err(e) => return log::line(&format!("question window failed: {e}")),
    };
    let work = win::primary_work_area();
    let size = window.outer_size().unwrap_or_default();
    let (w, h) = (size.width as i32, size.height as i32);
    let _ = window.set_position(PhysicalPosition::new(work.right - w - MARGIN, work.bottom - h - MARGIN));
    let _ = window.show();
}
