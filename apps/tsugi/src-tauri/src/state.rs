//! Tsugi's state: the settings, and the board as it was last read. One thread reads it again when a file changes, and
//! every minute for the days that pass and for folders that can't be watched.

use crate::{flow, mail, servers, tray, window, wording};
use chrono::{Local, NaiveDate, Utc};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tsugi_core::board::{self, Board};
use tsugi_core::settings::Settings;

/// Emitted when the board changed, so the window can redraw.
pub const READ: &str = "tsugi-read";
const EVERY: Duration = Duration::from_secs(60);
/// An editor or the sync client writes in several steps.
const QUIET: Duration = Duration::from_millis(150);

#[derive(Default)]
pub struct Inner {
    pub settings: Settings,
    pub board: Option<Board>,
    /// Why the settings or the folder can't be read.
    pub problem: Option<String>,
    /// When Claude may be asked again.
    pub words_after: Option<Instant>,
    pub servers: servers::Checks,
    pub mail: servers::Checks,
}

impl Inner {
    /// Reads the folder; `by` is who changed it since the last time.
    pub fn read(&mut self, by: &str) {
        let Some(folder) = &self.settings.folder else { return };
        match board::refresh(folder, self.board.as_ref(), today(), &Utc::now().to_rfc3339(), by) {
            Ok(board) => (self.board, self.problem) = (Some(board), None),
            // The last board stays on screen, with the reason above it.
            Err(e) => self.problem = Some(e),
        }
    }
}

pub struct Tsugi {
    inner: Mutex<Inner>,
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

    /// Reads again now instead of at the next minute.
    pub fn refresh(&self) {
        let _ = self.wake.send(());
    }

    pub fn change_settings(&self, settings: Settings) -> Result<(), String> {
        let file = settings_file()?;
        // A broken file may name clients: it is for the person to repair, not to be replaced.
        Settings::load(&file)?;
        settings.save(&file)?;
        let mut inner = self.lock();
        *inner = Inner { settings, ..Inner::default() };
        inner.read("file");
        // The thread watches the folder of these settings from now on.
        self.refresh();
        Ok(())
    }
}

pub fn settings_file() -> Result<PathBuf, String> {
    // `make tsugi-sample` keeps its settings apart from an installed Tsugi's.
    let sample = std::env::var_os("TSUGI_CONFIG").filter(|_| cfg!(debug_assertions)).map(PathBuf::from);
    let installed = || std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("com.datenwissenschaften.tsugi"));
    let config = sample.or_else(installed).ok_or("APPDATA is not set")?;
    Ok(config.join("settings.json"))
}

pub fn setup(handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let mut inner = Inner::default();
    match settings_file().and_then(|file| Settings::load(&file)) {
        Ok(settings) => inner.settings = settings,
        Err(e) => inner.problem = Some(e),
    }
    inner.read("file");
    let (wake, woken) = channel();
    handle.manage(Tsugi {
        inner: Mutex::new(inner),
        wake: wake.clone(),
    });
    window::create(handle)?;
    tray::create(handle)?;
    if !std::env::args().any(|a| a == "--hidden") {
        window::show(handle);
    }
    if !cfg!(debug_assertions) {
        flow::install();
    }
    let handle = handle.clone();
    std::thread::spawn(move || keep_reading(&handle, &wake, &woken));
    Ok(())
}

fn keep_reading(handle: &AppHandle, wake: &Sender<()>, woken: &Receiver<()>) {
    let tsugi = handle.state::<Tsugi>();
    let mut watched: Option<(PathBuf, RecommendedWatcher)> = None;
    loop {
        let folder = tsugi.lock().settings.folder.clone();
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
        wording::start(handle);
        servers::start(handle);
        mail::start(handle);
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
