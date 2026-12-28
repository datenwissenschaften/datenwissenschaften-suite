//! What the tray icon shows: Shizuka's tier as a dot, a muted microphone as a badge, a waiting
//! update as a white dot, and a tooltip.

use crate::kanade::Snapshot;
use crate::state::{lock, Tomo};
use crate::tray::ID;
use crate::tray_icon;
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tomo_core::shizuka::tier::Tier;
use tomo_core::update::{tooltip, Waiting};

#[derive(Default, PartialEq, Clone)]
pub struct Look {
    tier: Option<Tier>,
    muted: Option<bool>,
    fan: String,
    sound: String,
    waiting: Option<Waiting>,
}

fn update(handle: &AppHandle, change: impl FnOnce(&mut Look)) {
    let look = {
        let tomo = handle.state::<Tomo>();
        let mut look = lock(&tomo.look);
        let before = look.clone();
        change(&mut look);
        if *look == before {
            return;
        }
        look.clone()
    };
    // Tray calls wait for the main thread, so no lock is held across them.
    let Some(tray) = handle.tray_by_id(ID) else { return };
    let _ = tray.set_icon(Some(tray_icon::render(look.tier, look.muted, look.waiting.is_some())));
    let _ = tray.set_tooltip(Some(tooltip(look.waiting.as_ref(), &look.fan, &look.sound)));
}

pub fn set_tier(handle: &AppHandle, tier: Option<Tier>, tip: String) {
    update(handle, |l| (l.tier, l.fan) = (tier, tip));
}

pub fn set_muted(handle: &AppHandle, muted: Option<bool>, tip: String) {
    update(handle, |l| (l.muted, l.sound) = (muted, tip));
}

pub fn set_waiting(handle: &AppHandle, waiting: Waiting) {
    update(handle, |l| l.waiting = Some(waiting));
}

pub fn fan_tip(s: &Value) -> String {
    let mode = if s["mode"] == "auto" { "Auto" } else { "fixed" };
    let fan = s["fan"].as_i64().map(|f| format!(" · fan {f} rpm")).unwrap_or_default();
    format!("Shizuka: {} ({mode}){fan}", s["tier"].as_str().unwrap_or("?"))
}

pub fn sound_tip(s: &Snapshot) -> String {
    let mic = match s.muted {
        None => "not connected",
        Some(true) => "muted",
        Some(false) => "on",
    };
    format!("Kanade: {} · microphone {mic}", s.current.as_deref().unwrap_or("other output"))
}
