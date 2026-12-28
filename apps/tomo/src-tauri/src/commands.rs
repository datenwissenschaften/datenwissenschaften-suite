//! The pop-up's and the question window's calls.

use crate::kanade::{Action, Snapshot};
use crate::state::{self, lock, Tomo};
use crate::{ichi, shizuka, tray};
use serde::Serialize;
use serde_json::Value;
use suite_i18n::tr;
use tauri::{AppHandle, State};
use tomo_core::settings::Sections;
use tomo_core::shizuka::control::{Question, Telemetry};

type Res<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    sections: Sections,
    settings_error: Option<String>,
    /// Shizuka's status while on, `null` while off.
    shizuka: Value,
    /// The bridge's readings (read-only, also while off).
    telemetry: Option<Telemetry>,
    kanade: Snapshot,
    ichi: Value,
    /// The new version that waits: what to say, and the button's text when Tomo can restart into it.
    update: Option<(String, Option<String>)>,
}

#[tauri::command]
pub fn overview(handle: AppHandle, tomo: State<Tomo>) -> Overview {
    Overview {
        sections: lock(&tomo.settings).sections,
        settings_error: lock(&tomo.settings_error).clone(),
        shizuka: tomo.shizuka.status(),
        telemetry: shizuka::telemetry(),
        kanade: tomo.kanade.snapshot(),
        ichi: ichi::info(),
        update: tray::waiting(&handle).map(|w| (w.text(), w.restarts.then(|| w.menu()))),
    }
}

/// async: switching registers hotkeys and starts threads, which must not run on the main thread.
#[tauri::command]
pub async fn section_set(handle: AppHandle, name: String, on: bool) -> Res<()> {
    state::set_section(&handle, &name, on)
}

#[tauri::command]
pub fn shizuka_send(handle: AppHandle, tomo: State<Tomo>, name: String, value: Option<String>) -> Res<()> {
    // Said here: `dispatch` also answers the local HTTP API, which stays English.
    if !tomo.shizuka.is_on() {
        return Err(tr!("Shizuka is off in Tomo"));
    }
    tomo.shizuka.dispatch(&handle, &name, value.as_deref())
}

#[tauri::command]
pub fn shizuka_question(tomo: State<Tomo>) -> Option<Question> {
    lock(&tomo.shizuka.question).clone()
}

#[tauri::command]
pub fn kanade_next(tomo: State<Tomo>) -> Res<()> {
    tomo.kanade.send(Action::Next)
}

#[tauri::command]
pub fn kanade_pick(tomo: State<Tomo>, name: String) -> Res<()> {
    tomo.kanade.send(Action::Pick(name))
}

#[tauri::command]
pub fn kanade_mute(tomo: State<Tomo>) -> Res<()> {
    tomo.kanade.send(Action::ToggleMute)
}

#[tauri::command]
pub fn update_now(handle: AppHandle) {
    tray::update_now(&handle);
}

#[tauri::command]
pub fn quit(handle: AppHandle) {
    handle.exit(0);
}
