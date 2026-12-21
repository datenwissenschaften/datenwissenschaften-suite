//! How answers and overrides move the learned biases.

use super::context::Context;
use super::model::{keys, round, Model};
use super::tier::Tier;

/// No bias ever goes beyond +-1.5.
pub const BIAS_LIMIT: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackKind {
    TooLoud,
    Right,
    MorePower,
}

impl FeedbackKind {
    pub fn parse(name: &str) -> Option<FeedbackKind> {
        [FeedbackKind::TooLoud, FeedbackKind::Right, FeedbackKind::MorePower]
            .into_iter()
            .find(|k| k.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            FeedbackKind::TooLoud => "too_loud",
            FeedbackKind::Right => "right",
            FeedbackKind::MorePower => "more_power",
        }
    }

    /// How a fixed mode or a held tier moves: one step down, none or one up.
    pub fn step(self) -> i8 {
        match self {
            FeedbackKind::TooLoud => -1,
            FeedbackKind::Right => 0,
            FeedbackKind::MorePower => 1,
        }
    }

    /// How far one answer moves the tolerance.
    fn delta(self) -> f64 {
        match self {
            FeedbackKind::TooLoud => -0.35,
            FeedbackKind::Right => 0.0,
            FeedbackKind::MorePower => 0.4,
        }
    }
}

/// Each table's share of a lesson.
fn share(table: &str) -> f64 {
    if table == "hour" {
        0.2
    } else {
        0.4
    }
}

impl Model {
    /// Shifts the tolerance for `ctx` by `delta` (negative = quieter), less so once it has answers.
    pub fn learn(&mut self, ctx: &Context, delta: f64) {
        let n = self.counts.get(&ctx.key()).copied().unwrap_or(0);
        let rate = (1.0 / (1.0 + 0.3 * f64::from(n))).max(0.3);
        for (table, key) in keys(ctx) {
            let value = self.bias(table, key) + delta * share(table) * rate;
            let value = round(value.clamp(-BIAS_LIMIT, BIAS_LIMIT), 3);
            self.bias.entry(table.to_string()).or_default().insert(key.to_string(), value);
        }
        self.counts.insert(ctx.key(), n + 1);
    }

    pub fn feedback(&mut self, ctx: &Context, kind: FeedbackKind) {
        self.learn(ctx, kind.delta());
    }

    /// The user picked another tier than Auto would have.
    pub fn override_tier(&mut self, ctx: &Context, auto: Tier, chosen: Tier) {
        let diff = chosen.level() - auto.level();
        if diff != 0 {
            self.learn(ctx, 0.3 * f64::from(diff));
        }
    }
}
