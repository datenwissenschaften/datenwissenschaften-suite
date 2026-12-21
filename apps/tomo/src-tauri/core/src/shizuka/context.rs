//! The situation a decision is made in. Its fields and names match the Python Shizuka's
//! `Context`, so `feedback.jsonl` keeps one format.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioKind {
    Headphones,
    Music,
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Hour {
    Day,
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fullscreen {
    Game,
    Fullscreen,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Context {
    pub audio: AudioKind,
    /// The focused executable, lower case, e.g. `vscodium.exe`.
    pub app: String,
    pub hour: Hour,
    pub on_ac: bool,
    pub fullscreen: Option<Fullscreen>,
}

impl AudioKind {
    pub fn name(self) -> &'static str {
        match self {
            AudioKind::Headphones => "headphones",
            AudioKind::Music => "music",
            AudioKind::Silent => "silent",
        }
    }
}

impl Hour {
    /// Nights are from 22:00 to 07:00 local time.
    pub fn of(hour: u32) -> Hour {
        if !(7..22).contains(&hour) {
            Hour::Night
        } else {
            Hour::Day
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Hour::Day => "day",
            Hour::Night => "night",
        }
    }
}

impl Context {
    /// The key answers are counted under: audio situation and app.
    pub fn key(&self) -> String {
        format!("{}|{}", self.audio.name(), self.app)
    }
}
