//! Hako (箱, the clipboard history) as a section of Tomo. While on, a thread hears every clipboard change and
//! keeps what may be kept, sealed with DPAPI in `%LOCALAPPDATA%\Tomo\hako`. Ctrl+Alt+V shows the strip along the
//! bottom of the screen; Enter pastes into the app that was in front. The rules are in `tomo_core::hako`.

mod clipboard;
pub mod commands;

use crate::state::{lock, Tomo};
use crate::{log, win};
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use suite_i18n::tr;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tomo_core::hako::{may_keep, Content, History, Kind, Store};
use tomo_core::panel::get_or_build;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_QUIT};

pub const LABEL: &str = "hako";
/// The strip's height in logical pixels.
const HEIGHT: f64 = 300.0;

/// The listener's way back to Tomo (its window procedure has no other context).
static APP: OnceLock<AppHandle> = OnceLock::new();
/// The window that was in front when the strip opened.
static PREVIOUS: AtomicIsize = AtomicIsize::new(0);

#[derive(Default)]
pub struct Service {
    window: Mutex<()>,
    history: Mutex<History>,
    /// The listener thread's id while the section is on.
    thread: Mutex<Option<u32>>,
}

pub fn folder() -> PathBuf {
    crate::saga::index_file().with_file_name("hako")
}

pub fn store() -> Store<'static> {
    Store {
        dir: folder(),
        seal: &clipboard::Dpapi,
    }
}

fn now() -> u64 {
    win::now() as u64
}

impl Service {
    pub fn set_on(&self, handle: &AppHandle, on: bool) {
        let mut thread = lock(&self.thread);
        match (on, *thread) {
            (true, None) => {
                let _ = APP.set(handle.clone());
                *lock(&self.history) = store().load();
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let mut msg = MSG::default();
                    // SAFETY: creates this thread's message queue before its id is handed out.
                    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
                    let _ = tx.send(unsafe { GetCurrentThreadId() });
                    clipboard::listen(on_change);
                    log::line("Hako off");
                });
                *thread = rx.recv().ok();
                log::line(&format!("Hako on with {} clips", lock(&self.history).clips.len()));
            }
            (false, Some(id)) => {
                // SAFETY: posting WM_QUIT ends the listener's message loop.
                *thread = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) }.err().map(|_| id);
                // The history stays on disk, not in memory.
                *lock(&self.history) = History::default();
                if let Some(w) = handle.get_webview_window(LABEL) {
                    let _ = w.hide();
                }
            }
            _ => {}
        }
    }

    /// Changes the history, saves it and deletes the image files of cards that left it. While off, the history
    /// is read from disk for the change and not kept in memory.
    pub fn change<T>(&self, f: impl FnOnce(&mut History) -> (T, Vec<tomo_core::hako::Clip>)) -> Result<T, String> {
        let on = lock(&self.thread).is_some();
        let mut history = lock(&self.history);
        if !on {
            *history = store().load();
        }
        let (out, gone) = f(&mut history);
        let store = store();
        store.forget(&gone);
        let saved = store.save(&history);
        if !on {
            *history = History::default();
        }
        saved.map(|()| out)
    }

    /// The history as it is now (read from disk while off).
    pub fn snapshot(&self) -> History {
        if lock(&self.thread).is_some() {
            lock(&self.history).clone()
        } else {
            store().load()
        }
    }
}

/// A clipboard change: kept unless private, from an excluded app, empty or too large.
fn on_change(change: clipboard::Change) {
    let Some(handle) = APP.get() else { return };
    let tomo = handle.state::<Tomo>();
    let settings = lock(&tomo.settings).hako.clone();
    if !may_keep(change.marks, &change.source, &settings) {
        return;
    }
    let content = match clipboard::read() {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(e) => return log::line(&format!("Hako: {e}")),
    };
    let result = tomo.hako.change(|h| match h.add(&content, &change.source, now(), &settings) {
        Some(added) => (Some(added.id), added.dropped),
        None => (None, Vec::new()),
    });
    match result {
        Ok(Some(id)) => {
            if let Content::Image { png, .. } = &content {
                if let Err(e) = store().save_image(id, png) {
                    log::line(&format!("Hako: image not saved: {e}"));
                }
            }
            let _ = handle.emit_to(LABEL, "hako:changed", ());
        }
        Ok(None) => {}
        Err(e) => log::line(&format!("Hako: history not saved: {e}")),
    }
}

/// Puts a card on the clipboard, hides the strip and pastes into the app that was in front.
pub fn paste(handle: &AppHandle, id: u64) -> Result<(), String> {
    let tomo = handle.state::<Tomo>();
    let clip = lock(&tomo.hako.history).get(id).cloned().ok_or_else(|| tr!("That clip is gone."))?;
    let content = match clip.kind {
        Kind::Text | Kind::Link => Content::Text(clip.text.clone()),
        Kind::Files => Content::Files(clip.text.lines().map(String::from).collect()),
        Kind::Image => Content::Image {
            png: store().image(id)?,
            thumb: String::new(),
        },
    };
    clipboard::write(&content)?;
    if let Some(w) = handle.get_webview_window(LABEL) {
        let _ = w.hide();
    }
    clipboard::paste_into(PREVIOUS.load(Ordering::SeqCst));
    tomo.hako.change(|h| {
        h.touch(id, now());
        ((), Vec::new())
    })?;
    log::line(&format!("Hako pasted a {:?} clip", clip.kind));
    Ok(())
}

fn build(handle: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App("hako.html".into()))
        .title("Hako")
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(false)
        .visible(false)
        .build()?;
    let dark = window.theme().map_or(true, |t| t == Theme::Dark);
    let _ = window.set_background_color(Some(if dark { Color(0x14, 0x14, 0x17, 0xff) } else { Color(0xfb, 0xfa, 0xf8, 0xff) }));
    let w = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => {
            let _ = w.hide();
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = w.hide();
        }
        _ => {}
    });
    Ok(window)
}

/// Along the bottom of the work area of the monitor under the mouse, with a small margin.
fn show(window: &WebviewWindow) {
    let (_, work, _) = win::cursor_work_area();
    let scale = window.scale_factor().unwrap_or(1.0);
    let (margin, h) = ((12.0 * scale) as i32, (HEIGHT * scale) as i32);
    let _ = window.set_size(PhysicalSize::new((work.width() - 2 * margin).max(200) as u32, h as u32));
    let _ = window.set_position(PhysicalPosition::new(work.left + margin, work.bottom - h - margin));
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit_to(LABEL, "hako:show", ());
}

/// Ctrl+Alt+V and the pop-up: show the strip, or hide it when it has the focus. Remembers the window in front
/// first, to paste into. Its own thread: building a window on the main thread would hang Tomo.
pub fn toggle(handle: &AppHandle) {
    let front = clipboard::foreground();
    let handle = handle.clone();
    std::thread::spawn(move || {
        let once = &handle.state::<Tomo>().hako.window;
        let window = match get_or_build(once, || handle.get_webview_window(LABEL), || build(&handle)) {
            Ok(w) => w,
            Err(e) => return log::line(&format!("Hako window failed: {e}")),
        };
        if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
            let _ = window.hide();
            return;
        }
        // Not Tomo's own windows: the strip, the pop-up.
        let own = window.hwnd().is_ok_and(|w| w.0 as isize == front)
            || handle
                .get_webview_window(crate::popup::LABEL)
                .and_then(|p| p.hwnd().ok())
                .is_some_and(|w| w.0 as isize == front);
        if !own {
            PREVIOUS.store(front, Ordering::SeqCst);
        }
        show(&window);
    });
}
