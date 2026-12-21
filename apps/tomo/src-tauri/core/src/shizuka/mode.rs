//! Auto, or one fixed tier.

use super::tier::Tier;
use serde::{Deserialize, Serialize};

/// Auto lets the governor decide; the others hold one tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Auto,
    Quiet,
    Balanced,
    Performance,
}

impl Mode {
    pub fn fixed(self) -> Option<Tier> {
        match self {
            Mode::Auto => None,
            Mode::Quiet => Some(Tier::Quiet),
            Mode::Balanced => Some(Tier::Balanced),
            Mode::Performance => Some(Tier::Performance),
        }
    }

    pub fn of(tier: Tier) -> Mode {
        match tier {
            Tier::Quiet => Mode::Quiet,
            Tier::Balanced => Mode::Balanced,
            Tier::Performance => Mode::Performance,
        }
    }

    pub fn parse(name: &str) -> Option<Mode> {
        if name == "auto" {
            return Some(Mode::Auto);
        }
        Tier::parse(name).map(Mode::of)
    }

    /// The next mode in Auto, Quiet, Balanced, Performance order.
    pub fn cycle(self) -> Mode {
        match self {
            Mode::Auto => Mode::Quiet,
            Mode::Quiet => Mode::Balanced,
            Mode::Balanced => Mode::Performance,
            Mode::Performance => Mode::Auto,
        }
    }
}
