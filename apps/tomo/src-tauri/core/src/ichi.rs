//! Ichi (位置, "position"): which display a new window belongs on.
//! Rules: `%LOCALAPPDATA%\Ichi\rules.json`, read as Ichi wrote it.

use serde::Deserialize;

/// Seconds after the first placement to check again (Electron apps restore their own bounds).
pub const RECHECKS: [f64; 3] = [0.4, 1.2, 3.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub rect: Rect,
    pub work: Rect,
    pub primary: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Rule {
    #[serde(default)]
    pub exe: String,
    pub display: String,
    #[serde(default)]
    pub maximize: bool,
}

/// The display `selector` names (portrait, primary, laptop, left or right), as an index into `displays`.
pub fn select(selector: &str, displays: &[Display]) -> Option<usize> {
    let index = |found: Option<&Display>| found.and_then(|f| displays.iter().position(|d| std::ptr::eq(d, f)));
    let landscape = |d: &&Display| d.rect.height() <= d.rect.width();
    match selector {
        "portrait" => index(displays.iter().find(|d| !landscape(d))),
        "primary" => index(displays.iter().find(|d| d.primary)),
        "left" => index(displays.iter().min_by_key(|d| d.rect.left)),
        "right" => index(displays.iter().max_by_key(|d| d.rect.right)),
        // With the primary and a portrait display, the one other landscape display is the laptop panel.
        "laptop" => {
            let rest: Vec<&Display> = displays.iter().filter(|d| !d.primary).filter(landscape).collect();
            index((rest.len() == 1).then(|| rest[0]))
        }
        _ => None,
    }
}

/// Reads `rules.json`; broken rules place nothing, as in Ichi.
pub fn parse_rules(text: Option<&str>) -> Vec<Rule> {
    text.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

/// The first rule for `exe` (a lower-case file name).
pub fn rule_for<'a>(rules: &'a [Rule], exe: &str) -> Option<&'a Rule> {
    rules.iter().find(|r| r.exe.to_lowercase() == exe)
}
