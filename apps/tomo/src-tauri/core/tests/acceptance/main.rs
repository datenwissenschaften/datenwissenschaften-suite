//! Step definitions for the Gherkin features in `tests/features`, one module per section.

mod asking;
mod control;
mod control_checks;
mod fumi;
mod fumi_net;
mod hako;
mod kanade;
mod learning;
mod mock;
mod saga;
mod sample;
mod settings;
mod shizuka;
mod update;

use cucumber::World;
use serde_json::Value;
use std::collections::BTreeMap;
use tomo_core::ichi::{Display, Rule};
use tomo_core::kanade::KanadeConfig;
use tomo_core::settings::Settings;
use tomo_core::shizuka::asking::AskTiming;
use tomo_core::shizuka::audio::{Level, OutputKind};
use tomo_core::shizuka::context::{AudioKind, Context, Hour};
use tomo_core::shizuka::control::{Controller, Effects, Entry};
use tomo_core::shizuka::disk::DiskWatch;
use tomo_core::shizuka::governor::Governor;
use tomo_core::shizuka::mode::Mode;
use tomo_core::shizuka::model::Model;
use tomo_core::shizuka::settings::ShizukaSettings;
use tomo_core::shizuka::tier::Tier;

#[derive(Debug, Default, World)]
pub struct W {
    demand: f64,
    governor: Option<Governor>,
    switched: Option<Tier>,
    model: Model,
    saved: Option<Model>,
    before: f64,
    timing: Option<AskTiming>,
    gaming: bool,
    outputs: BTreeMap<String, OutputKind>,
    level: Level,
    disk: DiskWatch,
    warning: Option<String>,
    ever_warned: bool,
    ctl: Option<Controller>,
    last_now: Option<f64>,
    fx: Effects,
    settings_saved: bool,
    model_saved: bool,
    log: Vec<Entry>,
    modes: Vec<Mode>,
    configured: Vec<String>,
    connected: Vec<String>,
    next: Option<String>,
    kanade: Option<KanadeConfig>,
    displays: Vec<(String, Display)>,
    rules: Vec<Rule>,
    tomo: Option<Result<Settings, String>>,
    shizuka_settings: Option<ShizukaSettings>,
    panel_build_ms: u64,
    panel_windows: u32,
    saga: saga::Saga,
    fumi: fumi::Fumi,
    waiting: Option<tomo_core::update::Waiting>,
    hako: hako::Hako,
}

pub fn tier(name: &str) -> Tier {
    Tier::parse(name).unwrap_or_else(|| panic!("no tier {name}"))
}

pub fn ctx(app: &str) -> Context {
    Context {
        audio: AudioKind::Silent,
        app: app.to_string(),
        hour: Hour::Day,
        on_ac: true,
        fullscreen: None,
    }
}

pub fn list(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// The model in play: the controller's once Shizuka runs, the bare one otherwise.
pub fn model(w: &W) -> &Model {
    w.ctl.as_ref().map_or(&w.model, |c| &c.model)
}

pub fn status(w: &W) -> Value {
    w.ctl.as_ref().expect("Shizuka runs").status()
}

fn main() {
    // The runner's futures outgrow Windows' 1 MB main-thread stack in debug builds.
    let runner = std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(|| futures::executor::block_on(W::cucumber().fail_on_skipped().run_and_exit("tests/features")));
    runner.expect("the test thread starts").join().expect("the test thread ends");
}
