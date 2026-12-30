//! Tsugi's state: the folder, and the board as it was last read. One thread reads it again when a file changes, and
//! every minute for the days that pass and for folders that can't be watched.

use crate::{tray, window};
use chrono::{Local, NaiveDate, Utc};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use suite_i18n::tr;
use tauri::{AppHandle, Emitter, Manager};
use tsugi_core::board::{self, Board};

/// Emitted when the board changed, so the window can redraw.
pub const READ: &str = "tsugi-read";
const EVERY: Duration = Duration::from_secs(60);
/// An editor or the sync client writes in several steps.
const QUIET: Duration = Duration::from_millis(150);

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    folder: Option<PathBuf>,
}

#[derive(Default)]
pub struct Inner {
    pub folder: Option<PathBuf>,
    pub board: Option<Board>,
    /// Why the folder can't be read.
    pub problem: Option<String>,
}

impl Inner {
    /// Reads the folder; `by` is who changed it since the last time.
    pub fn read(&mut self, by: &str) {
        let Some(folder) = &self.folder else { return };
        match board::refresh(folder, self.board.as_ref(), today(), &Utc::now().to_rfc3339(), by) {
            Ok(board) => (self.board, self.problem) = (Some(board), None),
            // The last board stays on screen, with the reason above it.
            Err(e) => self.problem = Some(e),
        }
    }
}

pub struct Tsugi {
    inner: Mutex<Inner>,
    settings: PathBuf,
    wake: Sender<()>,
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

impl Tsugi {
    /// A poisoned lock still holds usable state; Tsugi keeps going rather than dying in the tray.
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn use_folder(&self, folder: PathBuf) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(&Settings { folder: Some(folder.clone()) }).map_err(|e| e.to_string())?;
        let write = std::fs::create_dir_all(self.settings.parent().unwrap_or(Path::new("."))).and_then(|()| std::fs::write(&self.settings, json));
        write.map_err(|e| tr!("the settings can't be saved: {error}", error = e))?;
        let mut inner = self.lock();
        *inner = Inner {
            folder: Some(folder),
            ..Inner::default()
        };
        inner.read("file");
        // The thread watches the new folder from now on.
        let _ = self.wake.send(());
        Ok(())
    }
}

pub fn setup(handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // `make tsugi-sample` keeps its setting apart from an installed Tsugi's.
    let sample = std::env::var_os("TSUGI_CONFIG").filter(|_| cfg!(debug_assertions));
    let config: PathBuf = sample.map_or_else(|| handle.path().app_config_dir(), |dir| Ok(dir.into()))?;
    let settings = config.join("settings.json");
    // A missing or broken file asks for the folder again; there is nothing else in it to lose.
    let saved: Settings = std::fs::read(&settings).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut inner = Inner {
        folder: saved.folder,
        ..Inner::default()
    };
    inner.read("file");
    let (wake, woken) = channel();
    handle.manage(Tsugi {
        inner: Mutex::new(inner),
        settings,
        wake: wake.clone(),
    });
    window::create(handle)?;
    tray::create(handle)?;
    if !std::env::args().any(|a| a == "--hidden") {
        window::show(handle);
    }
    let handle = handle.clone();
    std::thread::spawn(move || keep_reading(&handle, &wake, &woken));
    Ok(())
}

fn keep_reading(handle: &AppHandle, wake: &Sender<()>, woken: &Receiver<()>) {
    let tsugi = handle.state::<Tsugi>();
    let mut watched: Option<(PathBuf, RecommendedWatcher)> = None;
    loop {
        let folder = tsugi.lock().folder.clone();
        if watched.as_ref().map(|(f, _)| f) != folder.as_ref() {
            watched = folder.and_then(|f| watch(&f, wake.clone()).ok().map(|w| (f, w)));
        }
        let changed = {
            let mut inner = tsugi.lock();
            let before = (inner.board.clone(), inner.problem.clone());
            inner.read("file");
            before != (inner.board.clone(), inner.problem.clone())
        };
        if changed {
            show(handle);
        }
        if woken.recv_timeout(EVERY).is_ok() {
            while woken.recv_timeout(QUIET).is_ok() {}
        }
    }
}

fn watch(folder: &Path, wake: Sender<()>) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // Tsugi's own log lines are no news.
        if event.map_or(true, |e| e.paths.iter().any(|p| p.extension().is_some_and(|x| x == "md"))) {
            let _ = wake.send(());
        }
    })?;
    watcher.watch(folder, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

/// Updates the tray and tells the window.
pub fn show(handle: &AppHandle) {
    tray::show(handle);
    let _ = handle.emit(READ, ());
}
