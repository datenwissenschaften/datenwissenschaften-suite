//! The Hako strip's and the Clips tab's calls.

use super::{folder, now, paste, toggle};
use crate::state::{self, lock, Tomo};
use serde::Serialize;
use suite_i18n::tr;
use tauri::{AppHandle, State};
use tomo_core::hako::Clip;
use tomo_core::settings::HakoSettings;

type Res<T> = Result<T, String>;

/// The strip shows at most this many cards for a search.
const SHOWN: usize = 150;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    settings: HakoSettings,
    clips: usize,
    pinned: usize,
    folder: String,
}

#[tauri::command]
pub fn hako_overview(tomo: State<Tomo>) -> Overview {
    let history = tomo.hako.snapshot();
    Overview {
        settings: lock(&tomo.settings).hako.clone(),
        clips: history.clips.len(),
        pinned: history.clips.iter().filter(|c| c.pinned).count(),
        folder: folder().to_string_lossy().into_owned(),
    }
}

/// The cards for a search, pinned first, then newest first.
#[tauri::command]
pub fn hako_list(tomo: State<Tomo>, query: String) -> Vec<Clip> {
    lock(&tomo.hako.history).search(&query).into_iter().take(SHOWN).cloned().collect()
}

/// async: pasting waits for the app in front.
#[tauri::command]
pub async fn hako_paste(handle: AppHandle, id: u64) -> Res<()> {
    paste(&handle, id)
}

#[tauri::command]
pub fn hako_pin(tomo: State<Tomo>, id: u64, pinned: bool) -> Res<()> {
    tomo.hako.change(|h| (h.pin(id, pinned), Vec::new())).map(drop)
}

#[tauri::command]
pub fn hako_delete(tomo: State<Tomo>, id: u64) -> Res<()> {
    tomo.hako.change(|h| ((), h.delete(id).into_iter().collect()))
}

/// Deletes every unpinned card, or every card.
#[tauri::command]
pub fn hako_clear(tomo: State<Tomo>, pinned_too: bool) -> Res<()> {
    tomo.hako.change(|h| ((), h.clear(pinned_too)))?;
    crate::log::line(if pinned_too {
        "Hako history cleared, pinned too"
    } else {
        "Hako history cleared"
    });
    Ok(())
}

#[tauri::command]
pub fn hako_settings_set(handle: AppHandle, tomo: State<Tomo>, settings: HakoSettings) -> Res<()> {
    if settings.max_items == 0 || settings.max_days == 0 {
        return Err(tr!("Hako keeps at least one clip for at least one day."));
    }
    state::set_hako(&handle, settings.clone())?;
    tomo.hako.change(|h| ((), h.trim(&settings, now())))
}

#[tauri::command]
pub fn hako_toggle(handle: AppHandle) {
    toggle(&handle);
}
