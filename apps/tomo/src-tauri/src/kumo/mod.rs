//! Kumo (雲, cloud; formerly the Electron Klaus): the drop-down Claude Code panel as a section of
//! Tomo. A frameless panel at the top of the monitor under the mouse, 55 % of its height, running `~/.claude/launchers/claude-home.cmd` with
//! `CLAUDE_PANEL=1` (the Claude Code hooks then block shutdown while it works). Closing only hides it.

pub mod commands;
mod pty;

use crate::state::lock;
use crate::{log, win};
use portable_pty::CommandBuilder;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tomo_core::panel::{dock, get_or_build};

pub const LABEL: &str = "panel";
/// A click on the tray takes the focus away first, so "just lost focus" still counts as focused.
const BLUR_GRACE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Panel {
    session: Mutex<Option<pty::Session>>,
    /// Held while the panel window is found or built, so two opens at once build one window.
    window: Mutex<()>,
    last_blur: Mutex<Option<Instant>>,
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map_or_else(|| PathBuf::from(r"C:\Users\marti"), PathBuf::from)
}

/// `TOMO_PANEL_COMMAND` runs another program instead (e.g. `cmd.exe`), as `KLAUS_COMMAND` did.
fn command() -> CommandBuilder {
    let mut cmd = match std::env::var_os("TOMO_PANEL_COMMAND") {
        Some(program) => CommandBuilder::new(program),
        None => {
            let mut c = CommandBuilder::new(std::env::var_os("ComSpec").unwrap_or_else(|| r"C:\Windows\System32\cmd.exe".into()));
            c.args(["/c".into(), home().join(r".claude\launchers\claude-home.cmd").into_os_string()]);
            c
        }
    };
    cmd.env("CLAUDE_PANEL", "1");
    // Claude Code's own session variables would point the panel's transcripts at the wrong session.
    for (key, _) in std::env::vars_os() {
        let k = key.to_string_lossy();
        if k == "CLAUDECODE" || k.starts_with("CLAUDE_CODE_") {
            cmd.env_remove(&key);
        }
    }
    cmd
}

fn build(handle: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App("panel.html".into()))
        .title("Kumo")
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        // No shadow: an undecorated window keeps an invisible border for it, which would spill onto the next display.
        .shadow(false)
        .visible(false)
        .background_color(Color(0x14, 0x14, 0x17, 0xff))
        .build()?;
    let (w, h) = (window.clone(), handle.clone());
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = w.hide();
        }
        WindowEvent::Focused(false) => *lock(&h.state::<crate::state::Tomo>().kumo.last_blur) = Some(Instant::now()),
        _ => {}
    });
    Ok(window)
}

fn show(window: &WebviewWindow) {
    let (_, work, _) = win::cursor_work_area();
    let r = dock(work);
    let _ = window.set_size(PhysicalSize::new(r.width() as u32, r.height() as u32));
    let _ = window.set_position(PhysicalPosition::new(r.left, r.top));
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit_to(LABEL, "panel:focus", ());
}

/// Ctrl+Alt+K, the tray and the pop-up: show the panel, or hide it when it has the focus.
/// Runs on its own thread, since building the panel on the main thread would hang Tomo.
pub fn toggle(handle: &AppHandle) {
    let handle = handle.clone();
    std::thread::spawn(move || {
        let once = &handle.state::<crate::state::Tomo>().kumo.window;
        let window = match get_or_build(once, || handle.get_webview_window(LABEL), || build(&handle)) {
            Ok(w) => w,
            Err(e) => return log::line(&format!("Kumo panel failed: {e}")),
        };
        let blurred = lock(&handle.state::<crate::state::Tomo>().kumo.last_blur).is_some_and(|t| t.elapsed() < BLUR_GRACE);
        if window.is_visible().unwrap_or(false) && (window.is_focused().unwrap_or(false) || blurred) {
            let _ = window.hide();
        } else {
            show(&window);
        }
    });
}
