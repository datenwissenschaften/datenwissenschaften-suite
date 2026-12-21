//! Kanade (奏, "to play music"): which output comes next, and its config.
//! Config: `%LOCALAPPDATA%\Kanade\config.json`, read as Kanade wrote it.

use serde::Deserialize;

const DEFAULT_OUTPUTS: [&str; 2] = ["Speakers (Sound Blaster G3)", "Headphones (Realtek(R) Audio)"];
const DEFAULT_MICROPHONE: &str = "Microphone (Shure MV7)";

#[derive(Clone, Debug, PartialEq)]
pub struct KanadeConfig {
    /// Output names in switching order, cleaned.
    pub outputs: Vec<String>,
    /// The microphone kept as the default recording device, cleaned.
    pub microphone: String,
}

#[derive(Deserialize)]
struct Raw {
    outputs: Option<Vec<String>>,
    microphone: Option<String>,
}

impl KanadeConfig {
    /// Missing keys and a missing or broken file use the defaults, as in Kanade.
    pub fn from_json(text: Option<&str>) -> KanadeConfig {
        let raw: Option<Raw> = text.and_then(|t| serde_json::from_str(t).ok());
        let (outputs, microphone) = raw.map_or((None, None), |r| (r.outputs, r.microphone));
        KanadeConfig {
            outputs: outputs.map_or_else(
                || DEFAULT_OUTPUTS.iter().map(|s| s.to_string()).collect(),
                |o| o.iter().map(|n| clean(n)).collect(),
            ),
            microphone: clean(microphone.as_deref().unwrap_or(DEFAULT_MICROPHONE)),
        }
    }
}

/// A USB device plugged into another port shows up as "Microphone (2- Shure MV7)".
pub fn clean(name: &str) -> String {
    // The Python Kanade's `re.sub(r"\(\d+- ", "(", name)`.
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(i) = rest.find('(') {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && rest[digits..].starts_with("- ") {
            rest = &rest[digits + 2..];
        }
    }
    out.push_str(rest);
    out
}

/// The configured output after `current` among the connected ones (the first if `current` isn't one).
pub fn next_output(outputs: &[String], connected: &[String], current: Option<&str>) -> Option<String> {
    let available: Vec<&String> = outputs.iter().filter(|o| connected.contains(o)).collect();
    let at = available.iter().position(|o| Some(o.as_str()) == current);
    let next = at.map_or(0, |i| (i + 1) % available.len().max(1));
    available.get(next).map(|o| o.to_string())
}
