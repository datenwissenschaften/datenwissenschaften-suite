//! Where the evidence behind a deadline or a statement is: a place the settings name, or else the file itself.

use crate::settings::Settings;
use std::path::PathBuf;
use suite_i18n::tr;

#[derive(Debug, Clone, PartialEq)]
pub enum Proof {
    Url(String),
    Folder(PathBuf),
    /// Shown in its folder, never opened.
    File(PathBuf),
}

/// `key`: a category (`evidence/trivy`), `handbook`, or the name of a deadline.
pub fn proof(settings: &Settings, key: &str) -> Result<Proof, String> {
    if let Some(target) = settings.links.get(key) {
        if target.starts_with("https:") {
            return crate::link(target).map(Proof::Url);
        }
        let folder = PathBuf::from(target);
        // Only folders: opening a file could start a program.
        return if folder.is_absolute() && folder.is_dir() {
            Ok(Proof::Folder(folder))
        } else {
            Err(tr!("{path} is not a folder", path = target))
        };
    }
    let file = if key == "handbook" {
        settings.handbook.clone().filter(|p| p.is_file())
    } else {
        // A deadline without a place of its own comes from the calendar.
        let key = if key.contains('/') { key } else { "status/calendar" };
        settings.folder.as_ref().and_then(|root| crate::folder::newest(root, key))
    };
    file.map(Proof::File).ok_or_else(|| tr!("there is no evidence file for this"))
}
