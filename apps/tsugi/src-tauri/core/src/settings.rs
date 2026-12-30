//! Tsugi's settings, in the app's config folder.

use crate::mail::Mail;
use crate::servers::Servers;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use suite_i18n::tr;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The todos.
    pub folder: Option<PathBuf>,
    /// Names of clients. What mentions one never goes to Claude.
    pub clients: Vec<String>,
    pub servers: Servers,
    pub mail: Mail,
}

impl Settings {
    /// A missing file is a first start. A broken one is an error: it may name clients.
    pub fn load(file: &Path) -> Result<Settings, String> {
        let failed = |e: String| tr!("{file} can't be read: {error}", file = file.display(), error = e);
        match std::fs::read(file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| failed(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(failed(e.to_string())),
        }
    }

    pub fn save(&self, file: &Path) -> Result<(), String> {
        let write = || {
            std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
            let new = file.with_extension("json.new");
            std::fs::write(&new, serde_json::to_vec_pretty(self)?)?;
            std::fs::rename(&new, file)
        };
        write().map_err(|e: std::io::Error| tr!("the settings can't be saved: {error}", error = e))
    }

    pub fn names_a_client(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        self.clients.iter().map(|c| c.trim().to_lowercase()).any(|c| !c.is_empty() && text.contains(&c))
    }
}
