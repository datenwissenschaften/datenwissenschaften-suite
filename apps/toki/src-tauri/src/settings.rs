//! What must be known before the data file opens: where it is, and the theme. Kept in
//! `settings.json` in the app's config folder; everything else lives in the data file.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use suite_i18n::tr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// `None` means the default data file next to this settings file.
    pub data_file: Option<PathBuf>,
    /// `light`, `dark`, or `None` to follow Windows.
    pub theme: Option<String>,
}

impl Settings {
    /// A missing file means first start. A broken one is set aside, so the app still starts.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|e| {
            eprintln!("{} is not valid ({e}); starting with default settings", path.display());
            let _ = std::fs::rename(path, path.with_extension("json.broken"));
            Self::default()
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| tr!("{path} could not be saved: {error}", path = path.display(), error = e))
    }
}
