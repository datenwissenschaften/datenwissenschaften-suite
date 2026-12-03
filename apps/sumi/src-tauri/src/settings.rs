//! App settings in `settings.json`. Kept as a JSON object so keys only the renderer knows
//! (sidebarHidden, previewDismissed, …) survive.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

const MAX_RECENT: usize = 10;

pub struct Settings {
    path: PathBuf,
    value: Value,
}

fn defaults() -> Value {
    json!({
        "theme": "system",
        "fontSize": 16,
        "editorWidth": 780,
        "autosave": false,
        "buildOnSave": false,
        "spellcheck": true,
        "sidebarWidth": 260,
        "previewWidth": 520,
        "recent": [],
        "projects": {},
        "lastFolder": null,
        "bounds": null,
    })
}

impl Settings {
    /// Loads `dir/settings.json`. On first start, Pandown's settings file (`legacy`) is used.
    pub fn load(dir: &Path, legacy: Option<PathBuf>) -> Self {
        let path = dir.join("settings.json");
        let stored = std::fs::read_to_string(&path)
            .or_else(|_| legacy.map_or_else(|| Err(std::io::ErrorKind::NotFound.into()), std::fs::read_to_string))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or_else(|| json!({}));
        let mut settings = Self { path, value: defaults() };
        settings.merge(&stored);
        settings
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    fn object(&mut self) -> &mut Map<String, Value> {
        self.value.as_object_mut().expect("settings are an object")
    }

    /// Shallow merge, like `{ ...settings, ...patch }`.
    pub fn merge(&mut self, patch: &Value) {
        if let Some(patch) = patch.as_object() {
            let object = self.object();
            for (k, v) in patch {
                object.insert(k.clone(), v.clone());
            }
        }
    }

    pub fn save(&self) {
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&self.path, serde_json::to_string_pretty(&self.value).unwrap_or_default());
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.value.get(key).and_then(Value::as_str)
    }

    /// The build command set in Settings for a folder without a project file.
    pub fn custom_build(&self, dir: &Path) -> Option<String> {
        self.value["projects"][dir.to_string_lossy().as_ref()]["buildCommand"]
            .as_str()
            .map(String::from)
    }

    pub fn set_custom_build(&mut self, dir: &Path, command: Option<&str>) {
        let key = dir.to_string_lossy().into_owned();
        let projects = self.object().entry("projects").or_insert_with(|| json!({}));
        if !projects.is_object() {
            *projects = json!({});
        }
        let entry = projects.as_object_mut().unwrap().entry(key).or_insert_with(|| json!({}));
        match (entry.as_object_mut(), command) {
            (Some(e), Some(c)) => {
                e.insert("buildCommand".into(), c.into());
            }
            (Some(e), None) => {
                e.remove("buildCommand");
            }
            _ => {}
        }
    }

    pub fn remember_folder(&mut self, dir: &Path) {
        let dir = dir.to_string_lossy().into_owned();
        let mut recent: Vec<Value> = self.value["recent"].as_array().cloned().unwrap_or_default();
        recent.retain(|r| r.as_str() != Some(dir.as_str()));
        recent.insert(0, dir.clone().into());
        recent.truncate(MAX_RECENT);
        let object = self.object();
        object.insert("recent".into(), recent.into());
        object.insert("lastFolder".into(), dir.into());
    }

    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let b = &self.value["bounds"];
        Some((b["x"].as_f64()?, b["y"].as_f64()?, b["width"].as_f64()?, b["height"].as_f64()?))
    }

    pub fn set_bounds(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.object()
            .insert("bounds".into(), json!({ "x": x, "y": y, "width": width, "height": height }));
    }
}
