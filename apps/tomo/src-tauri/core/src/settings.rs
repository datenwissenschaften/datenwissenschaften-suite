//! Tomo's own settings: which sections run. Every section starts off (test mode), so Tomo never
//! fights the old tools over fans, audio defaults or hotkeys until a section is switched on.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sections {
    pub shizuka: bool,
    pub kanade: bool,
    pub ichi: bool,
    /// The panel; `klaus` is its name in settings files written before the rename.
    #[serde(alias = "klaus")]
    pub kumo: bool,
    /// Saga, the PDF search on Ctrl+Alt+F. On unless switched off.
    pub saga: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    pub sections: Sections,
    pub saga: SagaSettings,
}

/// Where Saga looks for PDFs and which folders it keeps from Claude.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default, rename_all = "camelCase")]
pub struct SagaSettings {
    /// Empty: `%USERPROFILE%\Dropbox`.
    pub root: String,
    pub exclude_from_claude: Vec<String>,
}

impl SagaSettings {
    pub fn root(&self, home: &std::path::Path) -> std::path::PathBuf {
        if self.root.trim().is_empty() {
            home.join("Dropbox")
        } else {
            self.root.trim().into()
        }
    }
}

/// Off until switched on (test mode), except Saga, which replaces no old tool.
impl Default for Sections {
    fn default() -> Sections {
        Sections {
            shizuka: false,
            kanade: false,
            ichi: false,
            kumo: false,
            saga: true,
        }
    }
}

pub const SECTIONS: [&str; 5] = ["shizuka", "kanade", "ichi", "kumo", "saga"];

impl Settings {
    /// No file means first start (all off but Saga); a file that doesn't parse is refused.
    pub fn from_json(text: Option<&str>) -> Result<Settings, String> {
        text.map_or(Ok(Settings::default()), |t| serde_json::from_str(t).map_err(|e| format!("Tomo settings: {e}")))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings always serialise")
    }

    pub fn is_on(&self, section: &str) -> bool {
        match section {
            "shizuka" => self.sections.shizuka,
            "kanade" => self.sections.kanade,
            "ichi" => self.sections.ichi,
            "kumo" => self.sections.kumo,
            "saga" => self.sections.saga,
            _ => false,
        }
    }

    /// Switches a section; unknown names are refused.
    pub fn set(&mut self, section: &str, on: bool) -> Result<(), String> {
        let slot = match section {
            "shizuka" => &mut self.sections.shizuka,
            "kanade" => &mut self.sections.kanade,
            "ichi" => &mut self.sections.ichi,
            "kumo" => &mut self.sections.kumo,
            "saga" => &mut self.sections.saga,
            _ => return Err(format!("There is no section {section}.")),
        };
        *slot = on;
        Ok(())
    }
}
