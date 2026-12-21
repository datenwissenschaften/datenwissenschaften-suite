//! The three tiers, the modes and how much power the workload needs.

use super::context::Fullscreen;
use serde::{Deserialize, Serialize};

/// What Shizuka applies: the ASUS fan profile plus the matching Windows power mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Quiet,
    Balanced,
    Performance,
}

impl Tier {
    pub fn level(self) -> i8 {
        self as i8
    }

    /// The tier at `level`, clamped to the three that exist.
    pub fn from_level(level: i8) -> Tier {
        match level {
            i8::MIN..=0 => Tier::Quiet,
            1 => Tier::Balanced,
            _ => Tier::Performance,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tier::Quiet => "quiet",
            Tier::Balanced => "balanced",
            Tier::Performance => "performance",
        }
    }

    pub fn parse(name: &str) -> Option<Tier> {
        [Tier::Quiet, Tier::Balanced, Tier::Performance].into_iter().find(|t| t.name() == name)
    }

    /// The ASUS "throttle thermal policy" (the Fn+F profiles) the admin bridge applies.
    pub fn fan_policy(self) -> u8 {
        match self {
            Tier::Balanced => 0,
            Tier::Performance => 1,
            Tier::Quiet => 2,
        }
    }

    pub fn from_fan_policy(policy: i64) -> Option<Tier> {
        [Tier::Quiet, Tier::Balanced, Tier::Performance]
            .into_iter()
            .find(|t| i64::from(t.fan_policy()) == policy)
    }
}

/// How much power the workload needs: below 1 Quiet, 1 to 2 Balanced, from 2 Performance.
pub fn demand(fast_load: f64, slow_load: f64, fullscreen: Option<Fullscreen>) -> f64 {
    let d = (fast_load / 50.0).max(slow_load / 30.0);
    let d = if fullscreen == Some(Fullscreen::Game) { d.max(2.2) } else { d };
    d.min(3.0)
}

pub fn tier_for(score: f64) -> Tier {
    match score {
        s if s < 1.0 => Tier::Quiet,
        s if s < 2.0 => Tier::Balanced,
        _ => Tier::Performance,
    }
}
