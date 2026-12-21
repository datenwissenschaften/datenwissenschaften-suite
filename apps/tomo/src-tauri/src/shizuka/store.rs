//! Shizuka's learned state, read and written as-is: `%LOCALAPPDATA%\Shizuka\model.json`,
//! `settings.json` and `feedback.jsonl`.

use std::io::Write;
use std::path::{Path, PathBuf};
use tomo_core::shizuka::control::Entry;
use tomo_core::shizuka::model::Model;
use tomo_core::shizuka::settings::ShizukaSettings;

pub fn dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(|| PathBuf::from("."), PathBuf::from);
    base.join("Shizuka")
}

pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

pub fn load_model() -> Model {
    std::fs::read_to_string(dir().join("model.json")).map_or_else(|_| Model::default(), |t| Model::from_json(&t))
}

pub fn load_settings() -> ShizukaSettings {
    ShizukaSettings::from_json(std::fs::read_to_string(dir().join("settings.json")).ok().as_deref())
}

pub fn save_model(model: &Model) -> std::io::Result<()> {
    write_atomic(&dir().join("model.json"), &model.to_json())
}

pub fn save_settings(settings: &ShizukaSettings) -> std::io::Result<()> {
    write_atomic(&dir().join("settings.json"), &settings.to_json())
}

pub fn append_feedback(entry: &Entry) -> std::io::Result<()> {
    let line = serde_json::to_string(entry).map_err(std::io::Error::other)?;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(dir().join("feedback.jsonl"))?;
    writeln!(f, "{line}")
}
