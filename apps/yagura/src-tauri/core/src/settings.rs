//! Yagura's local settings and how its own files are kept. They live in the app's config folder.

use crate::contract::is_name;
use crate::folder::Snapshot;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use suite_i18n::tr;

/// Hours between two runs of each category's collector. Late is twice that.
const DEFAULT_HOURS: [(&str, u32); 16] = [
    ("status/hosts", 1),
    ("status/wireguard", 1),
    ("status/mamori-status", 6),
    ("status/wazuh-alerts", 1),
    ("status/wazuh-agents", 1),
    ("status/uptime-monitors", 1),
    ("status/dns", 1),
    ("status/tools", 1),
    ("status/calendar", 1),
    ("status/advisories", 1),
    ("evidence/wazuh", 24),
    ("evidence/patching", 24),
    ("evidence/uptime", 24),
    ("evidence/trivy", 7 * 24),
    ("evidence/nmap", 7 * 24),
    ("evidence/nuclei", 7 * 24),
];
const MAX_HOURS: u32 = 366 * 24;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The evidence folder.
    pub folder: Option<PathBuf>,
    /// Names (hosts, agents, monitors, tools, domains, images, evidence categories) in the certification scope.
    pub in_scope: Vec<String>,
    /// Hours per category (`status/hosts`); 0 means not expected. Holds what differs from the defaults and every
    /// evidence category met so far, so one that disappears is missed.
    pub expected_hours: BTreeMap<String, u32>,
    /// The ISMS handbook's PDF and the folder with its Markdown files.
    pub handbook: Option<PathBuf>,
    pub handbook_sources: Option<PathBuf>,
    /// The note the handbook's build leaves when it fails, and removes when it works again.
    pub handbook_error: Option<PathBuf>,
}

impl Settings {
    pub fn hours(&self, key: &str) -> u32 {
        let default = || DEFAULT_HOURS.iter().find(|(k, _)| *k == key).map(|(_, h)| *h);
        self.expected_hours.get(key).copied().or_else(default).unwrap_or_else(|| {
            let category = key.trim_start_matches("evidence/");
            // Only exported history: nothing writes these any more.
            if category == "scope" || ["mamori-status-", "updates-"].iter().any(|p| category.starts_with(p)) {
                0
            } else if category.starts_with("backup") || category.starts_with("scope-") {
                24
            } else {
                7 * 24
            }
        })
    }

    /// Every category with its hours: the defaults, and what the settings add.
    pub fn expected(&self) -> BTreeMap<String, u32> {
        // Every status Yagura knows has a default; another one is left over from an older version.
        let added = self.expected_hours.keys().filter(|k| !k.starts_with("status/")).cloned();
        let keys = DEFAULT_HOURS.iter().map(|(k, _)| k.to_string()).chain(added);
        keys.map(|k| (k.clone(), self.hours(&k))).collect()
    }

    /// Remembers evidence categories met for the first time. True when there were any.
    pub fn learn(&mut self, snapshot: &Snapshot) -> bool {
        let met = snapshot.entries.iter().filter(|e| e.place.evidence).map(|e| e.place.key());
        let new: Vec<String> = met.filter(|key| !self.expected_hours.contains_key(key)).collect();
        for key in &new {
            self.expected_hours.insert(key.clone(), self.hours(key));
        }
        !new.is_empty()
    }

    /// The settings to keep after `self` was edited to `new`, or why they are refused.
    pub fn change(&self, mut new: Settings, config: &Path) -> Result<Settings, String> {
        let real = |path: &Path| std::fs::canonicalize(path).ok();
        if let Some(folder) = &new.folder {
            let root = real(folder)
                .filter(|f| f.is_dir())
                .ok_or_else(|| tr!("{path} is not a folder", path = folder.display()))?;
            // Yagura writes its own files, and never into the evidence folder.
            if real(config).is_some_and(|c| c.starts_with(&root)) {
                return Err(tr!("this folder holds Yagura's own files, choose another one"));
            }
        }
        if new
            .handbook
            .as_ref()
            .is_some_and(|p| !p.is_absolute() || !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        {
            return Err(tr!("the handbook must be a .pdf file"));
        }
        for (key, hours) in &new.expected_hours {
            let known = key
                .split_once('/')
                .is_some_and(|(kind, name)| matches!(kind, "status" | "evidence") && is_name(name));
            if !known || *hours > MAX_HOURS {
                return Err(tr!("{category}: give 0 to {max} hours", category = key, max = MAX_HOURS));
            }
        }
        new.in_scope = new.in_scope.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
        if new.folder != self.folder {
            // Another folder has other evidence; what is in it is learned again.
            new.expected_hours.retain(|key, _| DEFAULT_HOURS.iter().any(|(k, _)| k == key));
        }
        Ok(new)
    }
}

/// Loads one of Yagura's own files. A missing one means first start; a broken one is set aside and reported.
pub fn load<T: DeserializeOwned + Default>(file: &Path) -> (T, Option<String>) {
    let read = match std::fs::read(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (T::default(), None),
        read => read.map_err(|e| e.to_string()),
    };
    match read.and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string())) {
        Ok(value) => (value, None),
        Err(e) => {
            let _ = std::fs::rename(file, file.with_extension("json.broken"));
            (
                T::default(),
                Some(tr!("{file} was broken and is set aside: {error}", file = file.display(), error = e)),
            )
        }
    }
}

/// Written next to the file and then renamed, so a crash never leaves half a file.
pub fn save(file: &Path, value: &impl Serialize) -> Result<(), String> {
    let write = || {
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new(".")))?;
        let new = file.with_extension("json.new");
        std::fs::write(&new, serde_json::to_vec_pretty(value)?)?;
        std::fs::rename(&new, file)
    };
    write().map_err(|e| tr!("{file} can't be saved: {error}", file = file.display(), error = e))
}
