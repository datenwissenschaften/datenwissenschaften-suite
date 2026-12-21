//! When Shizuka may ask "How is it?": rarely, and never at a bad moment.

use super::context::Context;
use super::model::Model;

const MIN_INTERVAL: f64 = 40.0 * 60.0;
const MAX_PER_DAY: usize = 6;
const AFTER_START: f64 = 10.0 * 60.0;
const STABLE: f64 = 3.0 * 60.0;
const AWAY: f64 = 30.0;
/// Answers per context before asking only rarely.
const CONFIDENT: u32 = 3;
const RARE_INTERVAL: f64 = 3.0 * 3600.0;
const DAY: f64 = 86_400.0;

/// The moment's timing: when Shizuka started, how long the user has been idle, how long the tier held.
#[derive(Clone, Copy, Debug)]
pub struct AskTiming {
    pub started: f64,
    pub idle: f64,
    pub stable_for: f64,
    pub enabled: bool,
}

impl Model {
    pub fn should_ask(&self, now: f64, ctx: &Context, timing: AskTiming) -> bool {
        if !timing.enabled || ctx.fullscreen.is_some() || timing.idle > AWAY {
            return false;
        }
        if now - timing.started < AFTER_START || timing.stable_for < STABLE {
            return false;
        }
        if self.asks.iter().filter(|&&t| now - t < DAY).count() >= MAX_PER_DAY {
            return false;
        }
        let last = self.asks.iter().copied().fold(0.0, f64::max);
        if now - last < MIN_INTERVAL {
            return false;
        }
        self.counts.get(&ctx.key()).copied().unwrap_or(0) < CONFIDENT || now - last >= RARE_INTERVAL
    }

    pub fn asked(&mut self, now: f64) {
        self.asks.push(now);
    }
}
