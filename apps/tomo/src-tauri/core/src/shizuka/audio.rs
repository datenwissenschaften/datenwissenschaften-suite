//! Is sound playing, and does it go to headphones?

use super::context::AudioKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `PKEY_AudioEndpoint_FormFactor` values that mean headphones or a headset.
const HEADPHONES: u32 = 3;
const HEADSET: u32 = 5;
/// A peak above this counts as playing.
const PLAYING_PEAK: f64 = 0.003;
/// How fast the smoothed level falls per poll, so a short pause still counts as playing.
const DECAY: f64 = 0.7;

/// What the user said an output is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputKind {
    Headphones,
    Speaker,
}

impl OutputKind {
    pub fn parse(name: &str) -> Option<OutputKind> {
        match name {
            "headphones" => Some(OutputKind::Headphones),
            "speaker" => Some(OutputKind::Speaker),
            _ => None,
        }
    }
}

/// Best guess before the user says what is plugged in. The built-in analog jack calls itself
/// "Headphones" for anything plugged into it, speakers included, so it counts as a speaker.
pub fn guess_headphones(name: &str, form_factor: Option<u32>) -> bool {
    let lower = name.to_lowercase();
    if lower.contains("realtek") || lower.contains("high definition audio") {
        return false;
    }
    // Bluetooth earbuds sometimes report as speakers, so the name counts too.
    matches!(form_factor, Some(HEADPHONES | HEADSET)) || ["headphone", "headset", "earbud", "airpods", "buds"].iter().any(|w| lower.contains(w))
}

/// Whether `device` is headphones, and whether that is only a guess.
pub fn classify(outputs: &BTreeMap<String, OutputKind>, device: &str, form_factor: Option<u32>) -> (bool, bool) {
    match outputs.get(device) {
        Some(kind) => (*kind == OutputKind::Headphones, false),
        None => (guess_headphones(device, form_factor), true),
    }
}

/// The output's smoothed peak level.
#[derive(Clone, Copy, Debug, Default)]
pub struct Level(pub f64);

impl Level {
    pub fn add(&mut self, peak: f64) {
        self.0 = peak.max(self.0 * DECAY);
    }

    pub fn playing(self) -> bool {
        self.0 > PLAYING_PEAK
    }
}

pub fn situation(headphones: bool, playing: bool) -> AudioKind {
    match (headphones, playing) {
        (true, _) => AudioKind::Headphones,
        (false, true) => AudioKind::Music,
        (false, false) => AudioKind::Silent,
    }
}
