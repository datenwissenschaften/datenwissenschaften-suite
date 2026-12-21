//! What the Windows tab shows: the displays, which selector picks each, and the rules (read-only).

use super::{place, rules};
use serde_json::{json, Value};
use tomo_core::ichi::select;

const SELECTORS: [&str; 5] = ["portrait", "primary", "laptop", "left", "right"];

/// The displays with the selectors that pick each, and the rules, for the pop-up (read-only).
pub fn info() -> Value {
    let displays: Vec<_> = place::monitors().into_iter().map(|(_, d)| d).collect();
    let picked = |i: usize| SELECTORS.iter().filter(|s| select(s, &displays) == Some(i)).collect::<Vec<_>>();
    let list: Vec<Value> = displays
        .iter()
        .enumerate()
        .map(|(i, d)| json!({"width": d.rect.width(), "height": d.rect.height(), "left": d.rect.left, "top": d.rect.top, "primary": d.primary, "selectors": picked(i)}))
        .collect();
    let rules: Vec<Value> = rules()
        .iter()
        .map(|r| json!({"exe": r.exe, "display": r.display, "maximize": r.maximize}))
        .collect();
    json!({"displays": list, "rules": rules})
}
