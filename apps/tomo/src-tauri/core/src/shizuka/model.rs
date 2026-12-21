//! The learned noise tolerance: one bias per audio situation, app and time of day.
//! Stored in `%LOCALAPPDATA%\Shizuka\model.json` in the Python Shizuka's format.

use super::context::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const TABLES: [&str; 3] = ["audio", "app", "hour"];
const KEPT_ASKS: usize = 50;

/// The starting point before anything is learned.
fn prior(table: &str, key: &str) -> f64 {
    match (table, key) {
        ("audio", "headphones") => 0.35,
        ("audio", "music") => 0.2,
        ("hour", "night") => -0.25,
        _ => 0.0,
    }
}

pub(super) fn round(value: f64, digits: i32) -> f64 {
    let scale = 10f64.powi(digits);
    (value * scale).round() / scale
}

pub(super) fn keys(ctx: &Context) -> [(&'static str, &str); 3] {
    [("audio", ctx.audio.name()), ("app", &ctx.app), ("hour", ctx.hour.name())]
}

pub type Table = BTreeMap<String, f64>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    #[serde(default = "empty_tables")]
    pub bias: BTreeMap<String, Table>,
    /// Answers per context key (`audio|app`).
    #[serde(default)]
    pub counts: BTreeMap<String, u32>,
    /// When questions were asked (Unix seconds).
    #[serde(default)]
    pub asks: Vec<f64>,
}

fn empty_tables() -> BTreeMap<String, Table> {
    TABLES.iter().map(|t| (t.to_string(), Table::new())).collect()
}

impl Default for Model {
    fn default() -> Self {
        Model {
            bias: empty_tables(),
            counts: BTreeMap::new(),
            asks: Vec::new(),
        }
    }
}

impl Model {
    /// Reads `model.json`; a broken file starts from the priors, as the Python Shizuka did.
    pub fn from_json(text: &str) -> Model {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        let kept = Model {
            asks: self.asks[self.asks.len().saturating_sub(KEPT_ASKS)..].to_vec(),
            ..self.clone()
        };
        serde_json::to_string_pretty(&kept).expect("a model always serialises")
    }

    pub(super) fn bias(&self, table: &str, key: &str) -> f64 {
        self.bias.get(table).and_then(|t| t.get(key)).copied().unwrap_or_else(|| prior(table, key))
    }

    /// How much noise is fine in `ctx` (higher = more).
    pub fn tolerance(&self, ctx: &Context) -> f64 {
        keys(ctx).iter().map(|(table, key)| self.bias(table, key)).sum()
    }

    /// The three biases that make up the tolerance, rounded for display.
    pub fn explain(&self, ctx: &Context) -> BTreeMap<&'static str, f64> {
        keys(ctx).iter().map(|(table, key)| (*table, round(self.bias(table, key), 2))).collect()
    }

    /// The strongest learned biases as `table:key`, strongest first.
    pub fn top_biases(&self, n: usize) -> Vec<(String, f64)> {
        let mut items: Vec<(String, f64)> = self
            .bias
            .iter()
            .flat_map(|(table, t)| t.iter().map(move |(key, v)| (format!("{table}:{key}"), *v)))
            .filter(|(_, v)| v.abs() >= 0.05)
            .collect();
        items.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        items.truncate(n);
        items
    }
}
