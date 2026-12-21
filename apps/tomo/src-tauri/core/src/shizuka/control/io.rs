//! What goes into a tick or command, and what comes out.

use crate::shizuka::audio::OutputKind;
use crate::shizuka::context::{AudioKind, Context, Fullscreen, Hour};
use crate::shizuka::learning::FeedbackKind;
use crate::shizuka::mode::Mode;
use crate::shizuka::tier::Tier;
use serde::{Deserialize, Serialize};

/// A manual change (feedback, Fn+F, the power slider) is respected this long.
pub const OVERRIDE_HOLD: f64 = 15.0 * 60.0;

/// What the admin bridge publishes in `telemetry.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Telemetry {
    pub ts: Option<f64>,
    pub policy: Option<i64>,
    pub applied: Option<i64>,
    pub cpu_fan: Option<i64>,
    pub gpu_fan: Option<i64>,
    pub temp: Option<f64>,
}

/// One tick's sensor readings.
#[derive(Clone, Debug)]
pub struct Reading {
    pub now: f64,
    pub dt: f64,
    /// Whole-machine CPU load in percent since the last tick.
    pub load: f64,
    /// The default output's name and form factor, `None` without one.
    pub device: Option<String>,
    pub form_factor: Option<u32>,
    pub peak: f64,
    /// A microphone is being recorded from (a call).
    pub in_call: bool,
    /// The focused app, `None` for Tomo's own windows.
    pub app: Option<String>,
    pub hour: Hour,
    pub on_ac: bool,
    pub fullscreen: Option<Fullscreen>,
    pub idle: f64,
    /// The Windows power mode, when it is one of the three Shizuka uses.
    pub overlay: Option<Tier>,
    /// `None` while the bridge is not running.
    pub telemetry: Option<Telemetry>,
}

#[derive(Clone, Debug)]
pub enum Command {
    Mode(Mode),
    Cycle,
    Ask(bool),
    Output(OutputKind),
    Feedback(FeedbackKind),
}

/// A line for `feedback.jsonl`.
#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub ts: i64,
    pub kind: &'static str,
    pub tier: Tier,
    pub auto: Option<Tier>,
    pub ctx: Option<Context>,
    pub load: f64,
}

/// The "How is it?" question.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Question {
    pub tier: Tier,
    pub app: String,
    pub audio: AudioKind,
}

#[derive(Debug, Default)]
pub struct Effects {
    /// Set this Windows power mode and request this fan profile.
    pub apply: Option<Tier>,
    pub save_model: bool,
    pub save_settings: bool,
    pub log: Vec<Entry>,
    pub ask: Option<Question>,
}
