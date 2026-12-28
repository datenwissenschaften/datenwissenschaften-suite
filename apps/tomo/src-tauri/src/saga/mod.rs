//! Saga (探, the PDF search) as a section of Tomo: Ctrl+Alt+F shows its one window, the index in
//! `%LOCALAPPDATA%\Tomo\saga-index.sqlite` is brought up to date in the background, and the API key
//! lives in Windows Credential Manager. The rules are in `tomo_core::saga`.

pub mod commands;
mod embed;

use crate::state::{lock, Tomo};
use crate::{log, win};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use suite_i18n::tr;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tomo_core::panel::get_or_build;
use tomo_core::saga::extract::{Ocr, Tesseract};
use tomo_core::saga::{claude, semantic, Claude, Index, PlanCache, Scan};

pub const LABEL: &str = "saga";
/// The generic credential that holds the Anthropic API key.
pub const KEY_TARGET: &str = "com.datenwissenschaften.tomo.saga.anthropic";

#[derive(Default)]
pub struct Service {
    /// Held while the window is found or built, so two opens at once build one window.
    window: Mutex<()>,
    updating: AtomicBool,
    status: Mutex<Status>,
    /// Claude's plans for questions already asked today.
    pub plans: PlanCache,
    /// The embedding model once downloaded and loaded; until then Saga searches with words only.
    pub embedder: Mutex<Option<Arc<embed::Local>>>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub updating: bool,
    pub done: usize,
    pub total: usize,
    pub last: Option<Scan>,
    /// Local time of the last finished update.
    pub updated: Option<String>,
    pub error: Option<String>,
    /// The semantic model: "" (not yet), "downloading 42 %", "loading", "ready" or "failed: …".
    pub model: String,
    /// Documents embedded so far in this run, of how many.
    pub embedding: (usize, usize),
    pub chunks: usize,
}

pub fn index_file() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    local.join("Tomo").join("saga-index.sqlite")
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map_or_else(|| PathBuf::from(r"C:\Users\Default"), PathBuf::from)
}

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new_with_target(KEY_TARGET, "Tomo Saga", "anthropic").map_err(|e| tr!("Credential Manager: {error}", error = e))
}

/// `ANTHROPIC_API_KEY` from the environment (tests, development), else the stored credential.
fn api_key() -> Option<String> {
    std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .or_else(|| entry().ok()?.get_password().ok())
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

pub fn has_key() -> bool {
    api_key().is_some()
}

pub fn store_key(key: &str) -> Result<(), String> {
    let key = key.trim();
    if !key.starts_with("sk-ant-") {
        return Err(tr!("That does not look like an Anthropic API key (sk-ant-…)."));
    }
    entry()?.set_password(key).map_err(|e| tr!("Credential Manager: {error}", error = e))
}

pub fn forget_key() -> Result<(), String> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(tr!("Credential Manager: {error}", error = e)),
    }
}

/// `ANTHROPIC_BASE_URL` points Tomo at another endpoint (a local mock in tests).
pub fn claude() -> Option<Claude> {
    let base = std::env::var("ANTHROPIC_BASE_URL").unwrap_or_else(|_| claude::API.into());
    api_key().map(|key| Claude::new(&base, key))
}

impl Service {
    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    /// Switching the section on brings the index up to date.
    pub fn set_on(&self, handle: &AppHandle, on: bool) {
        if on {
            update(handle);
        }
    }
}

/// Brings the index up to date on its own thread; a second call while one runs does nothing.
pub fn update(handle: &AppHandle) {
    let tomo = handle.state::<Tomo>();
    if tomo.saga.updating.swap(true, Ordering::SeqCst) {
        return;
    }
    let (root, local, never) = {
        let saga = &lock(&tomo.settings).saga;
        (saga.root(&home()), saga.local_only(&home()), saga.never_index(&home()))
    };
    let handle = handle.clone();
    std::thread::spawn(move || {
        let service = &handle.state::<Tomo>().saga;
        let publish = |f: &dyn Fn(&mut Status)| {
            let status = {
                let mut s = lock(&service.status);
                f(&mut s);
                s.clone()
            };
            let _ = handle.emit_to(LABEL, "saga:index", status);
        };
        publish(&|s| {
            s.updating = true;
            s.error = None;
        });
        let tesseract = Tesseract::find();
        let result = Index::open(&index_file()).and_then(|mut index| {
            if !root.is_dir() {
                return Err(tr!("Saga's folder {folder} does not exist.", folder = root.display()));
            }
            index.update(&root, &local, &never, tesseract.as_ref().map(|t| t as &dyn Ocr), &|done, total| {
                publish(&|s| (s.done, s.total) = (done, total));
            })
        });
        match &result {
            Ok(scan) => log::line(&format!(
                "Saga index: {} files, {} pages; {} read in {} ms, {} removed, {} encrypted, {} failed, {} OCR pages, {} online-only",
                scan.files, scan.pages, scan.read, scan.ms, scan.removed, scan.encrypted, scan.failed, scan.ocr_pages, scan.online_only
            )),
            Err(e) => log::line(&format!("Saga index: {e}")),
        }
        publish(&|s| match &result {
            Ok(scan) => (s.last, s.updated) = (Some(scan.clone()), Some(win::local_time().1)),
            Err(e) => s.error = Some(e.clone()),
        });
        if result.is_ok() {
            if let Err(e) = embed(service, &publish) {
                log::line(&format!("Saga semantic index: {e}"));
                publish(&|s| s.model = format!("failed: {e}"));
            }
        }
        publish(&|s| s.updating = false);
        service.updating.store(false, Ordering::SeqCst);
    });
}

pub fn model_dir() -> PathBuf {
    index_file().with_file_name("models").join("multilingual-e5-small")
}

/// The semantic half of an update: download the model once, load it, embed what is new. Runs in
/// Windows' background mode (low CPU and I/O priority), so it never competes with the desktop.
/// Changes the status and sends it to the Saga window.
type Publish<'a> = &'a dyn Fn(&dyn Fn(&mut Status));

fn embed(service: &Service, publish: Publish) -> Result<(), String> {
    let _background = win::BackgroundMode::begin();
    let dir = model_dir();
    let last = std::sync::atomic::AtomicU64::new(0);
    let fetched = semantic::ensure_model(&dir, semantic::MODEL_URL, &semantic::MODEL_FILES, &|done, total| {
        // One update per percent, not per 64 KB.
        let pct = done * 100 / total.max(1);
        if last.swap(pct, Ordering::Relaxed) != pct {
            publish(&|s| s.model = format!("downloading {pct} %"));
        }
    })?;
    if fetched > 0 {
        log::line(&format!("Saga model downloaded ({fetched} files) to {}", dir.display()));
    }
    // Not `match lock(..)`: the guard would live through the match and the store below would deadlock.
    let loaded = lock(&service.embedder).clone();
    let model = match loaded {
        Some(m) => m,
        None => {
            publish(&|s| s.model = "loading".into());
            let m = Arc::new(embed::Local::load(&dir)?);
            *lock(&service.embedder) = Some(m.clone());
            m
        }
    };
    publish(&|s| s.model = "ready".into());
    let mut index = Index::open(&index_file())?;
    let done = index.embed_pending(model.as_ref(), &|done, total| publish(&|s| s.embedding = (done, total)))?;
    let (chunks, _) = index.semantic_counts(semantic::MODEL_ID);
    publish(&|s| {
        s.chunks = chunks;
        s.embedding = (0, 0);
    });
    if done.docs > 0 {
        log::line(&format!(
            "Saga semantic index: {} documents, {} pages, {} chunks embedded in {} ms; {chunks} chunks in all",
            done.docs, done.pages, done.chunks, done.ms
        ));
    }
    Ok(())
}

fn build(handle: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App("saga.html".into()))
        .title("Saga")
        .decorations(false)
        .resizable(true)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(false)
        .visible(false)
        .build()?;
    let dark = window.theme().map_or(true, |t| t == Theme::Dark);
    let _ = window.set_background_color(Some(if dark { Color(0x14, 0x14, 0x17, 0xff) } else { Color(0xfb, 0xfa, 0xf8, 0xff) }));
    let w = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = w.hide();
        }
    });
    Ok(window)
}

/// Centred on the monitor under the mouse, 60 % wide (at most 920 px) and 70 % high.
fn show(window: &WebviewWindow) {
    let (_, work, _) = win::cursor_work_area();
    let (w, h) = ((work.width() * 6 / 10).min(920), work.height() * 7 / 10);
    let _ = window.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = window.set_position(PhysicalPosition::new(work.left + (work.width() - w) / 2, work.top + (work.height() - h) / 4));
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit_to(LABEL, "saga:focus", ());
}

/// Ctrl+Alt+F, the tray and the pop-up: show the window (and refresh the index), or hide it when it has the focus.
/// Runs on its own thread, since building a window on the main thread would hang Tomo.
pub fn toggle(handle: &AppHandle) {
    let handle = handle.clone();
    std::thread::spawn(move || {
        let once = &handle.state::<Tomo>().saga.window;
        let window = match get_or_build(once, || handle.get_webview_window(LABEL), || build(&handle)) {
            Ok(w) => w,
            Err(e) => return log::line(&format!("Saga window failed: {e}")),
        };
        if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show(&window);
            update(&handle);
        }
    });
}
