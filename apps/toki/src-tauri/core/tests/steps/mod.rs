//! The shared scenario state and the steps several features use.

mod autocomplete;
mod budget;
mod catalog;
mod dashboard;
mod data_file;
mod duration;
mod entries;
mod rates;
mod report;
mod week;

use chrono::NaiveDate;
use cucumber::World;
use std::path::{PathBuf, MAIN_SEPARATOR_STR};
use tempfile::TempDir;
use toki_core::Store;

#[derive(Debug, World)]
#[world(init = Self::new)]
pub struct W {
    pub tmp: TempDir,
    pub store: Option<Store>,
    /// Why the last action that may fail failed.
    pub error: Option<String>,
    /// The last parsed duration, or why it was rejected.
    pub parsed: Option<Result<u32, String>>,
    pub suggestions: Vec<String>,
    pub budget: Option<toki_core::budget::Budget>,
    pub week: Option<toki_core::week::Week>,
    pub month: Option<toki_core::dashboard::Month>,
    pub report: Option<toki_core::report::Report>,
}

impl W {
    fn new() -> Self {
        Self {
            tmp: TempDir::new().expect("temp dir"),
            store: None,
            error: None,
            parsed: None,
            suggestions: Vec::new(),
            budget: None,
            week: None,
            month: None,
            report: None,
        }
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.tmp.path().join(rel.replace('/', MAIN_SEPARATOR_STR))
    }

    /// The open data file; scenarios that don't open one get a fresh one.
    pub fn store(&mut self) -> &Store {
        if self.store.is_none() {
            self.store = Some(Store::open(&self.path("toki.sqlite")).expect("data file"));
        }
        self.store.as_ref().unwrap()
    }

    /// Keeps the error of an action that may fail, for a later "fails with" step.
    pub fn attempt<T>(&mut self, result: toki_core::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(e) => {
                self.error = Some(e.to_string());
                None
            }
        }
    }

    pub fn failure(&self) -> &str {
        self.error.as_deref().expect("the action should have failed")
    }
}

/// A `YYYY-MM-DD` date from a step.
pub fn date(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").expect("YYYY-MM-DD")
}

/// A comma-separated list from a step.
pub fn list(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
