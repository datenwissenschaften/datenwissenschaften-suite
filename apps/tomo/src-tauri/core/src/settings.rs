//! Tomo's own settings: which sections run. Every section starts off (test mode), so Tomo never
//! fights the old tools over fans, audio defaults or hotkeys until a section is switched on.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sections {
    pub shizuka: bool,
    pub kanade: bool,
    pub ichi: bool,
    pub klaus: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    pub sections: Sections,
}

pub const SECTIONS: [&str; 4] = ["shizuka", "kanade", "ichi", "klaus"];

impl Settings {
    /// No file means first start (all off); a file that doesn't parse is refused.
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
            "klaus" => self.sections.klaus,
            _ => false,
        }
    }

    /// Switches a section; unknown names are refused.
    pub fn set(&mut self, section: &str, on: bool) -> Result<(), String> {
        let slot = match section {
            "shizuka" => &mut self.sections.shizuka,
            "kanade" => &mut self.sections.kanade,
            "ichi" => &mut self.sections.ichi,
            "klaus" => &mut self.sections.klaus,
            _ => return Err(format!("There is no section {section}.")),
        };
        *slot = on;
        Ok(())
    }
}
