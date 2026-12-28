//! Tomo's state and its settings file `%APPDATA%\com.datenwissenschaften.tomo\settings.json`, which
//! holds the section switches. A section runs only while switched on (test mode until then).

use crate::{fumi, hako, hotkeys, ichi, kanade, kumo, log, popup, saga, shizuka, tray};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Manager};
use tomo_core::settings::{FumiSettings, HakoSettings, SagaSettings, Settings};

pub struct Tomo {
    pub settings: Mutex<Settings>,
    /// Why the settings file was refused; every section stays off then.
    pub settings_error: Mutex<Option<String>>,
    settings_file: PathBuf,
    pub shizuka: shizuka::Service,
    pub kanade: kanade::Service,
    pub ichi: ichi::Service,
    pub kumo: kumo::Panel,
    pub saga: saga::Service,
    pub fumi: fumi::Service,
    pub hako: hako::Service,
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
        kumo: kumo::Panel::default(),
        saga: saga::Service::default(),
        fumi: fumi::Service::default(),
        hako: hako::Service::default(),
        look: Mutex::new(tray::Look::default()),
    });
    popup::create(handle)?;
    tray::create(handle)?;
    apply(handle);
    log::line("Tomo started");
    Ok(())
}

/// Changes the settings and saves them.
fn save(handle: &AppHandle, change: impl FnOnce(&mut Settings) -> Result<(), String>) -> Result<(), String> {
    let tomo = handle.state::<Tomo>();
    let text = {
        let mut settings = lock(&tomo.settings);
        change(&mut settings)?;
        settings.to_json()
    };
    std::fs::create_dir_all(tomo.settings_file.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    std::fs::write(&tomo.settings_file, text).map_err(|e| e.to_string())?;
    *lock(&tomo.settings_error) = None;
    Ok(())
}

/// Switches a section and saves the switches.
pub fn set_section(handle: &AppHandle, name: &str, on: bool) -> Result<(), String> {
    save(handle, |s| s.set(name, on))?;
    log::line(&format!("section {name} switched {}", if on { "on" } else { "off" }));
    apply(handle);
    Ok(())
}

/// Saga's folder and the folders it keeps from Claude.
pub fn set_saga(handle: &AppHandle, saga: SagaSettings) -> Result<(), String> {
    save(handle, |s| {
        s.saga = saga;
        Ok(())
    })?;
    log::line("Saga settings saved");
    Ok(())
}

/// Fumi's interval and its two switches (moving mail, forwarding invoices).
pub fn set_fumi(handle: &AppHandle, fumi: FumiSettings) -> Result<(), String> {
    save(handle, |s| {
        s.fumi = fumi;
        Ok(())
    })?;
    log::line(&format!(
        "Fumi settings saved: every {} min, moving mail {}, forwarding invoices {}",
        fumi.interval_minutes, fumi.sort_mail, fumi.forward_invoices
    ));
    Ok(())
}

/// Hako's caps and excluded apps.
pub fn set_hako(handle: &AppHandle, hako: HakoSettings) -> Result<(), String> {
    let line = format!(
        "Hako settings saved: {} clips, {} days, {} excluded apps",
        hako.max_items,
        hako.max_days,
        hako.exclude_apps.len()
    );
    save(handle, |s| {
        s.hako = hako;
        Ok(())
    })?;
    log::line(&line);
    Ok(())
}

/// Starts what is on and stops what is off: services, hotkeys and the tray menu.
fn apply(handle: &AppHandle) {
    let tomo = handle.state::<Tomo>();
    let s = lock(&tomo.settings).sections;
    tomo.shizuka.set_on(handle, s.shizuka);
    tomo.kanade.set_on(s.kanade);
    tomo.ichi.set_on(s.ichi);
    tomo.saga.set_on(handle, s.saga);
    tomo.fumi.set_on(handle, s.fumi);
    tomo.hako.set_on(handle, s.hako);
    hotkeys::sync(handle, s);
    tray::refresh_menu(handle);
}
