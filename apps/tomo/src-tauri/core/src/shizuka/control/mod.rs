//! The control loop's decisions (`engine.py`): every tick takes a `Reading` of the sensors and
//! returns the `Effects` the app must carry out (apply a tier, save files, log, ask).

mod commands;
mod io;
mod manual;
mod status;
mod tick;

pub use io::{Command, Effects, Entry, Question, Reading, Telemetry, OVERRIDE_HOLD};

use super::audio::Level;
use super::context::Context;
use super::governor::{Ema, Governor};
use super::model::Model;
use super::settings::ShizukaSettings;
use super::tier::Tier;

#[derive(Debug)]
pub struct Controller {
    pub settings: ShizukaSettings,
    pub model: Model,
    governor: Governor,
    fast: Ema,
    slow: Ema,
    level: Level,
    started: f64,
    /// The tier Shizuka last applied; `None` forces the next apply.
    applied: Option<Tier>,
    hold: Option<(Tier, f64)>,
    pending_question: Option<f64>,
    last_feedback: f64,
    last_ac: Option<bool>,
    ctx: Option<Context>,
    last: Option<Reading>,
    tier: Tier,
    score: f64,
    headphones: bool,
    guessed: bool,
}

const FAST_TAU: f64 = 8.0;
const SLOW_TAU: f64 = 90.0;

impl Controller {
    pub fn new(settings: ShizukaSettings, model: Model, now: f64) -> Controller {
        Controller {
            settings,
            model,
            governor: Governor::new(Tier::Balanced, now),
            fast: Ema::new(FAST_TAU),
            slow: Ema::new(SLOW_TAU),
            level: Level::default(),
            started: now,
            applied: None,
            hold: None,
            pending_question: None,
            last_feedback: f64::NEG_INFINITY,
            last_ac: None,
            ctx: None,
            last: None,
            tier: Tier::Balanced,
            score: 0.0,
            headphones: false,
            guessed: true,
        }
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }
}
