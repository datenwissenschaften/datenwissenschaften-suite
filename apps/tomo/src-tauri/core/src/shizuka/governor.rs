//! Turns the wanted tier into switches, with delays so the fans don't flap.

use super::tier::{tier_for, Tier};

const UP_DELAY: f64 = 6.0;
const DOWN_DELAY: f64 = 75.0;
/// Score margin for stepping down.
const DOWN_MARGIN: f64 = 0.15;

#[derive(Clone, Debug)]
pub struct Governor {
    pub tier: Tier,
    pub changed_at: f64,
    want_up_since: Option<f64>,
    want_down_since: Option<f64>,
}

impl Governor {
    pub fn new(tier: Tier, now: f64) -> Governor {
        Governor {
            tier,
            changed_at: now,
            want_up_since: None,
            want_down_since: None,
        }
    }

    /// Feeds the current score; returns the new tier when it switches. `cap` limits the tier (battery).
    pub fn update(&mut self, score: f64, now: f64, cap: Option<Tier>) -> Option<Tier> {
        let (mut target, mut lower) = (tier_for(score), tier_for(score + DOWN_MARGIN));
        if let Some(cap) = cap.filter(|&cap| target > cap) {
            (target, lower) = (cap, cap);
        }
        if target > self.tier {
            self.want_down_since = None;
            let since = *self.want_up_since.get_or_insert(now);
            return (now - since >= UP_DELAY).then(|| self.switch(target, now));
        }
        if lower < self.tier {
            self.want_up_since = None;
            let since = *self.want_down_since.get_or_insert(now);
            if now - since >= DOWN_DELAY {
                self.want_down_since = Some(now); // one step at a time
                return Some(self.switch(Tier::from_level(self.tier.level() - 1), now));
            }
            return None;
        }
        (self.want_up_since, self.want_down_since) = (None, None);
        None
    }

    pub fn force(&mut self, tier: Tier, now: f64) -> Option<Tier> {
        (self.want_up_since, self.want_down_since) = (None, None);
        (tier != self.tier).then(|| self.switch(tier, now))
    }

    fn switch(&mut self, tier: Tier, now: f64) -> Tier {
        self.tier = tier;
        self.changed_at = now;
        tier
    }
}

/// Exponential moving average with a time constant in seconds.
#[derive(Clone, Debug)]
pub struct Ema {
    tau: f64,
    pub value: f64,
}

impl Ema {
    pub fn new(tau: f64) -> Ema {
        Ema { tau, value: 0.0 }
    }

    pub fn add(&mut self, x: f64, dt: f64) -> f64 {
        let a = 1.0 - (-dt / self.tau).exp();
        self.value += a * (x - self.value);
        self.value
    }
}
