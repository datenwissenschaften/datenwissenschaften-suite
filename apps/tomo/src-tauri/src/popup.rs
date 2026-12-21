//! The pop-up: sections Fan, Audio, Windows and Panel, opened from the tray next to the clock.
//! Built hidden at start (building windows later on the main thread would hang Tomo).

use crate::win;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "popup";
const MARGIN: i32 = 10;
/// The tray click that closes the pop-up by taking its focus must not open it again.
const REOPEN_GUARD: Duration = Duration::from_millis(400);
static HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

pub fn create(handle: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App("index.html".into()))
        .title("Tomo")
        .inner_size(400.0, 640.0)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .background_color(tauri::window::Color(0x0b, 0x0d, 0x0f, 0xff))
        .build()?;
    let w = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => hide(&w),
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&w);
        }
        _ => {}
    });
    Ok(())
}

fn hide(window: &WebviewWindow) {
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        *crate::state::lock(&HIDDEN_AT) = Some(Instant::now());
    }
}

/// Above the taskbar at the mouse when opened from the tray; below a top bar otherwise.
pub fn show(handle: &AppHandle) {
    let Some(window) = handle.get_webview_window(LABEL) else { return };
    let (pt, work, monitor) = win::cursor_work_area();
    let size = window.outer_size().unwrap_or_default();
    let (w, h) = (size.width as i32, size.height as i32);
    let x = (pt.x - w / 2).clamp(work.left + MARGIN, (work.right - w - MARGIN).max(work.left + MARGIN));
    let y = if pt.y > (monitor.top + monitor.bottom) / 2 {
        work.bottom - h - MARGIN
    } else {
        work.top + MARGIN
    };
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn toggle(handle: &AppHandle) {
    let Some(window) = handle.get_webview_window(LABEL) else { return };
    if window.is_visible().unwrap_or(false) {
        hide(&window);
    } else if crate::state::lock(&HIDDEN_AT).is_none_or(|t| t.elapsed() > REOPEN_GUARD) {
        show(handle);
    }
}
