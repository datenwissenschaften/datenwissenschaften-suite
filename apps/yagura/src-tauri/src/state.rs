//! Yagura's state: what was last read, and its own files (`settings.json`, `seen.json`, `german.json`) in the app's config
//! folder. One thread reads the evidence folder at start, every minute, and when the settings change.

use crate::translator::Translator;
use crate::{tray, window};
use chrono::Utc;
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use yagura_core::alerts::{Reaction, Seen};
use yagura_core::folder::{Reader, Snapshot};
use yagura_core::handbook::{self, Handbook};
use yagura_core::settings::{self, Settings};
use yagura_core::translate::Translations;
use yagura_core::view::{view, View};

/// Emitted after every read, so the window can redraw.
pub const READ: &str = "yagura-read";
const EVERY: Duration = Duration::from_secs(60);

pub struct Inner {
    pub settings: Settings,
    pub seen: Seen,
    pub german: Translations,
    /// `None` until the folder was read for the first time.
    read: Option<(Snapshot, Option<Handbook>)>,
    /// Why one of Yagura's own files started over.
    pub problem: Option<String>,
}

impl Inner {
    pub fn view(&self) -> Option<View> {
        let (snapshot, handbook) = self.read.as_ref()?;
        Some(view(snapshot, handbook.clone(), &self.settings, &self.seen, &self.german, Utc::now()))
    }
}

pub struct Yagura {
    inner: Mutex<Inner>,
    pub config: PathBuf,
    wake: Sender<()>,
}

impl Yagura {
    /// A poisoned lock still holds usable state; Yagura keeps going rather than dying in the tray.
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        settings::save(&self.config.join("settings.json"), settings)
    }

    pub fn save_seen(&self, seen: &Seen) -> Result<(), String> {
        settings::save(&self.config.join("seen.json"), seen)
    }

    pub fn save_german(&self, german: &Translations) -> Result<(), String> {
        settings::save(&self.config.join("german.json"), german)
    }

    /// Reads again now instead of at the next minute.
    pub fn refresh(&self) {
        let _ = self.wake.send(());
    }

    /// Experiment yagura-attention: a local file only, one JSON line per alert group marked seen.
    pub fn log(&self, reaction: &Reaction) {
        let line = serde_json::to_string(reaction).unwrap_or_default();
        let file = std::fs::OpenOptions::new().create(true).append(true).open(self.config.join("attention.jsonl"));
        if let Err(e) = file.and_then(|mut f| writeln!(f, "{line}")) {
            eprintln!("attention log: {e}");
        }
    }
}

pub fn setup(handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    // `make yagura-sample` keeps its settings apart from an installed Yagura's.
    let sample = std::env::var_os("YAGURA_CONFIG").filter(|_| cfg!(debug_assertions));
    let config = sample.map_or_else(|| handle.path().app_config_dir(), |dir| Ok(dir.into()))?;
    let (settings, settings_problem) = settings::load(&config.join("settings.json"));
    let (seen, seen_problem) = settings::load(&config.join("seen.json"));
    // Only a cache: a broken one is translated again.
    let (german, _) = settings::load(&config.join("german.json"));
    let (wake, woken) = channel();
    handle.manage(Yagura {
        inner: Mutex::new(Inner {
            settings,
            seen,
            german,
            read: None,
            problem: settings_problem.or(seen_problem),
        }),
        config,
        wake,
    });
    window::create(handle)?;
    tray::create(handle)?;
    if !std::env::args().any(|a| a == "--hidden") {
        window::show(handle);
    }
    let handle = handle.clone();
    std::thread::spawn(move || keep_reading(&handle, &woken));
    Ok(())
}

fn keep_reading(handle: &AppHandle, woken: &Receiver<()>) {
    let yagura = handle.state::<Yagura>();
    let mut reader = Reader::default();
    let mut translator = Translator::default();
    loop {
        let settings = yagura.lock().settings.clone();
        // Reading may wait for the sync client, so the lock is not held meanwhile.
        let snapshot = reader.read(settings.folder.as_deref());
        let handbook = handbook::check(&settings);
        let english = snapshot.clone();
        {
            let mut inner = yagura.lock();
            // Settings changed meanwhile: that woke this thread, so it reads again at once.
            if inner.settings == settings {
                if inner.settings.learn(&snapshot) {
                    if let Err(e) = yagura.save_settings(&inner.settings) {
                        eprintln!("{e}");
                    }
                }
                inner.read = Some((snapshot, handbook));
            }
        }
        show(handle);
        if translator.run(&yagura, &english) {
            show(handle);
        }
        let _ = woken.recv_timeout(EVERY);
    }
}

/// Updates the tray and tells the window.
pub fn show(handle: &AppHandle) {
    let attention = handle.state::<Yagura>().lock().view().map(|v| v.attention.len());
    tray::show(handle, attention);
    let _ = handle.emit(READ, ());
}
