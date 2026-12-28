//! Kanade (sound) as a section of Tomo. A thread keeps a snapshot of the outputs and the microphone
//! every 2 s (read-only while off). Only while on does it keep the microphone as the default and
//! act on the hotkeys, so it never fights the old Kanade.

mod actions;
mod endpoints;

use actions::{act, refresh};
use suite_i18n::tr;

use crate::state::lock;
use crate::{log, tray};
use endpoints::Endpoints;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::AppHandle;
use tomo_core::kanade::KanadeConfig;

const TICK: Duration = Duration::from_secs(2);

pub enum Action {
    Next,
    Pick(String),
    ToggleMute,
}

#[derive(Clone, Default, Serialize)]
pub struct Snapshot {
    pub outputs: Vec<String>,
    pub connected: Vec<String>,
    pub current: Option<String>,
    pub microphone: String,
    /// `None` while the microphone is not connected.
    pub muted: Option<bool>,
}

pub struct Service {
    on: Arc<AtomicBool>,
    tx: Mutex<Sender<Action>>,
    snapshot: Arc<Mutex<Snapshot>>,
}

fn config() -> KanadeConfig {
    let path = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(r"Kanade\config.json");
    KanadeConfig::from_json(std::fs::read_to_string(path).ok().as_deref())
}

impl Service {
    pub fn start(handle: &AppHandle) -> Service {
        let (tx, rx) = channel::<Action>();
        let (on, snapshot) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Snapshot::default())));
        let (h, o, s) = (handle.clone(), on.clone(), snapshot.clone());
        std::thread::spawn(move || {
            crate::win::com_init();
            let audio = match Endpoints::new() {
                Ok(a) => a,
                Err(e) => return log::line(&format!("Kanade: Core Audio unavailable: {e}")),
            };
            let config = config();
            loop {
                let action = match rx.recv_timeout(TICK) {
                    Ok(a) => Some(a),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let on = o.load(Ordering::SeqCst);
                let result = refresh(&audio, &config, on).and_then(|snap| match action.filter(|_| on) {
                    Some(a) => act(&h, &audio, &config, &snap, a).and_then(|_| refresh(&audio, &config, on)),
                    None => Ok(snap),
                });
                match result {
                    Ok(snap) => {
                        let (muted, tip) = if on { (snap.muted, tray::sound_tip(&snap)) } else { (None, String::new()) };
                        tray::set_muted(&h, muted, tip);
                        *lock(&s) = snap;
                    }
                    Err(e) => log::line(&format!("Kanade: audio call failed: {e}")), // e.g. unplugged; the next tick retries
                }
            }
        });
        Service {
            on,
            tx: Mutex::new(tx),
            snapshot,
        }
    }

    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::SeqCst);
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.snapshot).clone()
    }

    pub fn send(&self, action: Action) -> Result<(), String> {
        if !self.on.load(Ordering::SeqCst) {
            return Err(tr!("Kanade is off in Tomo"));
        }
        lock(&self.tx).send(action).map_err(|e| e.to_string())
    }
}
