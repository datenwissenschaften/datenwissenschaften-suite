//! Tomo's own settings: which sections run, Saga's folders, Fumi's switches and Hako's caps. Every section starts off (test mode), so Tomo never
//! fights the old tools over fans, audio defaults or hotkeys until a section is switched on.

use serde::{Deserialize, Serialize};
use suite_i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sections {
    pub shizuka: bool,
    pub kanade: bool,
    pub ichi: bool,
    /// The Claude Code panel left in 3.7.0. Settings files from before still name it (first as `klaus`): read, never
    /// used or written.
    #[serde(alias = "klaus", skip_serializing)]
    pub kumo: bool,
    /// Saga, the PDF search on Ctrl+Alt+F. On unless switched off.
    pub saga: bool,
    /// Fumi, the mail sorting and Xolo forwarding. Off until switched on.
    pub fumi: bool,
    /// Hako, the clipboard history on Ctrl+Alt+V. Off until switched on: it reads everything copied.
    pub hako: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    pub sections: Sections,
    pub saga: SagaSettings,
    pub fumi: FumiSettings,
    pub hako: HakoSettings,
}

/// Hako's caps and the apps whose clips it never keeps (exe names, any case).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default, rename_all = "camelCase")]
pub struct HakoSettings {
    pub max_items: u32,
    pub max_days: u32,
    pub exclude_apps: Vec<String>,
}

impl Default for HakoSettings {
    fn default() -> HakoSettings {
        HakoSettings {
            max_items: 200,
            max_days: 30,
            exclude_apps: ["bitwarden.exe", "1password.exe", "keepass.exe", "keepassxc.exe"].map(String::from).to_vec(),
        }
    }
}

/// How often Fumi runs and what it may change. Both switches start off: a run then only reports what it
/// would move and send (a dry run).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default, rename_all = "camelCase")]
pub struct FumiSettings {
    pub interval_minutes: u32,
    /// Move inbox mail into the topic folders.
    pub sort_mail: bool,
    /// Send new company invoices to Xolo.
    pub forward_invoices: bool,
}

impl Default for FumiSettings {
    fn default() -> FumiSettings {
        FumiSettings {
            interval_minutes: 10,
            sort_mail: false,
            forward_invoices: false,
        }
    }
}

/// Where Saga looks for PDFs, which folders it never indexes, which it keeps from Claude and which
/// further folders it indexes for local search only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default, rename_all = "camelCase")]
pub struct SagaSettings {
    /// Empty: `%USERPROFILE%\Dropbox`.
    pub root: String,
    pub exclude_from_claude: Vec<String>,
    /// Never read, OCR'd, embedded or shown (client data, ISO 27001). `%VAR%` is expanded.
    pub exclude_from_index: Vec<String>,
    /// Indexed beside `root`, but nothing from them (not even a file name) ever goes to Claude. A folder
    /// that is gone (a locked vault) leaves the index at the next update. `%VAR%` is expanded. Empty: none.
    pub local_only_roots: Vec<String>,
}

/// Never indexed while `excludeFromIndex` is missing, so installs from before 3.4.1 get them too.
pub const CLIENT_FOLDERS: [&str; 3] = [
    r"%USERPROFILE%\Dropbox\Documents\Business\Clients",
    // A Cryptomator vault (encrypted); its unlocked drive is outside Saga's folder and never walked.
    r"%USERPROFILE%\Dropbox\Documents\Business\Clients-Vault",
    // The unlocked vault's client folder, so a local-only root on that drive never takes it in.
    r"D:\Clients",
];

impl Default for SagaSettings {
    fn default() -> SagaSettings {
        SagaSettings {
            root: String::new(),
            exclude_from_claude: Vec::new(),
            exclude_from_index: CLIENT_FOLDERS.map(String::from).to_vec(),
            local_only_roots: Vec::new(),
        }
    }
}

impl SagaSettings {
    /// The folders never to index, `%USERPROFILE%` expanded to `home` and other `%VAR%`s from the environment.
    pub fn never_index(&self, home: &std::path::Path) -> Vec<String> {
        self.follow_dropbox(expand_all(&self.exclude_from_index, home), home)
    }

    /// A folder under `%USERPROFILE%\Dropbox` also counts under Saga's folder when Dropbox moved there,
    /// so the client folders stay excluded after the move.
    fn follow_dropbox(&self, folders: Vec<String>, home: &std::path::Path) -> Vec<String> {
        let (dropbox, root) = (home.join("Dropbox"), self.root(home));
        let moved = |f: &String| {
            (root != dropbox)
                .then(|| std::path::Path::new(f).strip_prefix(&dropbox).ok())
                .flatten()
                .map(|rest| root.join(rest).to_string_lossy().into_owned())
        };
        folders.iter().flat_map(|f| std::iter::once(f.clone()).chain(moved(f))).collect()
    }

    /// The local-only roots, expanded like `never_index`.
    pub fn local_only(&self, home: &std::path::Path) -> Vec<String> {
        expand_all(&self.local_only_roots, home)
    }

    /// Every folder nothing may be sent to Claude from: excluded from Claude, local-only or never indexed.
    pub fn kept_from_claude(&self, home: &std::path::Path) -> Vec<String> {
        [
            self.follow_dropbox(expand_all(&self.exclude_from_claude, home), home),
            self.local_only(home),
            self.never_index(home),
        ]
        .concat()
    }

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
            fumi: false,
            hako: false,
        }
    }
}

pub const SECTIONS: [&str; 6] = ["shizuka", "kanade", "ichi", "saga", "fumi", "hako"];

impl Settings {
    /// No file means first start (all off but Saga); a file that doesn't parse is refused.
    pub fn from_json(text: Option<&str>) -> Result<Settings, String> {
        let s: Settings = text.map_or(Ok(Settings::default()), |t| {
            serde_json::from_str(t).map_err(|e| tr!("Tomo settings: {error}", error = e))
        })?;
        if s.fumi.interval_minutes == 0 {
            return Err(tr!("Tomo settings: fumi.intervalMinutes must be at least 1"));
        }
        if s.hako.max_items == 0 || s.hako.max_days == 0 {
            return Err(tr!("Tomo settings: hako.maxItems must be at least 1, and so must hako.maxDays"));
        }
        Ok(s)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings always serialise")
    }

    pub fn is_on(&self, section: &str) -> bool {
        match section {
            "shizuka" => self.sections.shizuka,
            "kanade" => self.sections.kanade,
            "ichi" => self.sections.ichi,
            "saga" => self.sections.saga,
            "fumi" => self.sections.fumi,
            "hako" => self.sections.hako,
            _ => false,
        }
    }

    /// Switches a section; unknown names are refused.
    pub fn set(&mut self, section: &str, on: bool) -> Result<(), String> {
        let slot = match section {
            "shizuka" => &mut self.sections.shizuka,
            "kanade" => &mut self.sections.kanade,
            "ichi" => &mut self.sections.ichi,
            "saga" => &mut self.sections.saga,
            "fumi" => &mut self.sections.fumi,
            "hako" => &mut self.sections.hako,
            _ => return Err(format!("There is no section {section}.")),
        };
        *slot = on;
        Ok(())
    }
}

fn expand_all(folders: &[String], home: &std::path::Path) -> Vec<String> {
    folders.iter().map(|f| expand(f.trim(), home)).filter(|f| !f.is_empty()).collect()
}

/// `%NAME%` replaced by its value; an unknown name stays as written.
fn expand(text: &str, home: &std::path::Path) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('%') {
        let Some((name, tail)) = after.split_once('%') else { break };
        let value = if name.eq_ignore_ascii_case("USERPROFILE") {
            Some(home.to_string_lossy().into_owned())
        } else {
            std::env::var(name).ok().filter(|_| !name.is_empty())
        };
        out += before;
        match value {
            Some(v) => {
                out += &v;
                rest = tail;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}
