//! The app's state: the settings and the open data file (or why it could not be opened).

use crate::settings::Settings;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use suite_i18n::tr;
use toki_core::Store;

pub type Res<T> = Result<T, String>;

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct App {
    settings_file: PathBuf,
    default_data_file: PathBuf,
    settings: Mutex<Settings>,
    store: Mutex<Result<Store, String>>,
}

impl App {
    /// Loads the settings in `config_dir` and opens (or creates) the data file they point to.
    pub fn start(config_dir: &Path) -> Self {
        let settings_file = config_dir.join("settings.json");
        let settings = Settings::load(&settings_file);
        let default_data_file = config_dir.join("toki.sqlite");
        let path = settings.data_file.clone().unwrap_or_else(|| default_data_file.clone());
        // Only the default file is created on first start. A chosen one that is missing (a sync
        // folder that hasn't synced yet) is not replaced by an empty file that would then conflict.
        let store = match &settings.data_file {
            Some(chosen) if !chosen.exists() => Err(tr!(
                "{path} is missing. If it is in a sync folder, wait until it has synced and restart Toki, or open another data file.",
                path = chosen.display()
            )),
            _ => Store::open(&path).map_err(err),
        };
        Self {
            store: Mutex::new(store),
            settings_file,
            default_data_file,
            settings: Mutex::new(settings),
        }
    }

    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        self.settings.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn save_settings(&self) -> Res<()> {
        self.settings().save(&self.settings_file)
    }

    pub fn data_file(&self) -> PathBuf {
        self.settings().data_file.clone().unwrap_or_else(|| self.default_data_file.clone())
    }

    /// Why the data file is not open, if it is not.
    pub fn data_error(&self) -> Option<String> {
        self.store.lock().unwrap_or_else(|e| e.into_inner()).as_ref().err().cloned()
    }

    /// Runs `f` on the open data file.
    pub fn with<T>(&self, f: impl FnOnce(&Store) -> toki_core::Result<T>) -> Res<T> {
        let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let store = store.as_ref().map_err(|e| tr!("No data file is open: {error}", error = e))?;
        f(store).map_err(err)
    }

    /// Switches to the data file at `path`; the setting only changes once it opened.
    pub fn use_data_file(&self, path: &Path) -> Res<()> {
        let opened = Store::open(path).map_err(err)?;
        *self.store.lock().unwrap_or_else(|e| e.into_inner()) = Ok(opened);
        self.settings().data_file = Some(path.to_path_buf()).filter(|p| *p != self.default_data_file);
        self.save_settings()
    }
}
