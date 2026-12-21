//! Tomo's state and its settings file `%APPDATA%\com.datenwissenschaften.tomo\settings.json`, which
//! holds the section switches. A section runs only while switched on (test mode until then).

use crate::{hotkeys, ichi, kanade, klaus, log, popup, shizuka, tray};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager};
use tomo_core::settings::Settings;

pub struct Tomo {
    pub settings: Mutex<Settings>,
    /// Why the settings file was refused; every section stays off then.
    pub settings_error: Mutex<Option<String>>,
    settings_file: PathBuf,
    pub shizuka: shizuka::Service,
    pub kanade: kanade::Service,
    pub ichi: ichi::Service,
    pub klaus: klaus::Panel,
    pub look: Mutex<tray::Look>,
}

/// A poisoned lock still holds usable state; Tomo keeps going rather than dying in the tray.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn read(file: &Path) -> Result<Settings, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => Settings::from_json(Some(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::from_json(None),
        Err(e) => Err(format!("Tomo settings: {e}")),
    }
}

pub fn setup(handle: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    log::init(handle.path().app_local_data_dir()?);
    let settings_file = handle.path().app_config_dir()?.join("settings.json");
    let read = read(&settings_file);
    let error = read.as_ref().err().cloned();
    if let Some(e) = &error {
        log::line(&format!("{e}; every section stays off"));
    }
    handle.manage(Tomo {
        settings: Mutex::new(read.unwrap_or_default()),
        settings_error: Mutex::new(error),
        settings_file,
        shizuka: shizuka::Service::start(handle),
        kanade: kanade::Service::start(handle),
        ichi: ichi::Service::default(),
        klaus: klaus::Panel::default(),
        look: Mutex::new(tray::Look::default()),
    });
    popup::create(handle)?;
    tray::create(handle)?;
    apply(handle);
    log::line("Tomo started");
    Ok(())
}

/// Switches a section and saves the switches.
pub fn set_section(handle: &AppHandle, name: &str, on: bool) -> Result<(), String> {
    let tomo = handle.state::<Tomo>();
    let text = {
        let mut settings = lock(&tomo.settings);
        settings.set(name, on)?;
        settings.to_json()
    };
    std::fs::create_dir_all(tomo.settings_file.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    std::fs::write(&tomo.settings_file, text).map_err(|e| e.to_string())?;
    *lock(&tomo.settings_error) = None;
    log::line(&format!("section {name} switched {}", if on { "on" } else { "off" }));
    apply(handle);
    Ok(())
}

/// Starts what is on and stops what is off: services, hotkeys and the tray menu.
fn apply(handle: &AppHandle) {
    let tomo = handle.state::<Tomo>();
    let s = lock(&tomo.settings).sections;
    tomo.shizuka.set_on(handle, s.shizuka);
    tomo.kanade.set_on(s.kanade);
    tomo.ichi.set_on(s.ichi);
    hotkeys::sync(handle, s);
    tray::refresh_menu(handle);
}
