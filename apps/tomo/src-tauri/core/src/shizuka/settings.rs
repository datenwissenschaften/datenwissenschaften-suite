//! Shizuka's `settings.json`, read and written in the Python Shizuka's format.

use super::audio::OutputKind;
use super::mode::Mode;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShizukaSettings {
    pub mode: Mode,
    /// Whether Shizuka may ask "How is it?".
    pub ask: bool,
    /// What the user said each output is, by device name.
    pub outputs: BTreeMap<String, OutputKind>,
}

impl ShizukaSettings {
    /// Unknown or broken values fall back to Auto, asking on and no outputs, as in Python.
    pub fn from_json(text: Option<&str>) -> ShizukaSettings {
        let data: Value = text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null);
        let outputs = data["outputs"].as_object().map_or_else(BTreeMap::new, |o| {
            o.iter()
                .filter_map(|(device, kind)| Some((device.clone(), OutputKind::parse(kind.as_str()?)?)))
                .collect()
        });
        ShizukaSettings {
            mode: data["mode"].as_str().and_then(Mode::parse).unwrap_or(Mode::Auto),
            ask: data["ask"].as_bool().unwrap_or(true),
            outputs,
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings always serialise")
    }
}
