//! What the window may ask for.

use crate::state::{self, today, Tsugi};
use crate::tray;
use chrono::NaiveDate;
use serde::Serialize;
use std::path::{Path, PathBuf};
use suite_i18n::tr;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tsugi_core::board::{self, Board, Refused, PLACES};
use tsugi_core::todo::Todo;

#[derive(Serialize)]
pub struct Shown {
    folder: Option<PathBuf>,
    today: NaiveDate,
    places: usize,
    board: Option<Board>,
    problem: Option<String>,
    /// The waiting version, and whether a restart installs it.
    update: Option<(String, bool)>,
}

#[tauri::command]
pub fn board(handle: AppHandle, tsugi: State<Tsugi>) -> Shown {
    let inner = tsugi.lock();
    Shown {
        folder: inner.folder.clone(),
        today: today(),
        places: PLACES,
        board: inner.board.clone().map(|b| b.shown(today())),
        problem: inner.problem.clone(),
        update: suite_updater::waiting(&handle),
    }
}

/// Changes the folder and reads it again before anything else can, so the log knows it was the person.
fn change<T>(handle: &AppHandle, tsugi: &Tsugi, write: impl FnOnce(&Path) -> Result<T, Refused>) -> Result<T, Refused> {
    let result = {
        let mut inner = tsugi.lock();
        let folder = inner.folder.clone().ok_or_else(|| tr!("choose a folder first"))?;
        // What others changed until now is theirs.
        inner.read("file");
        let result = write(&folder);
        inner.read("me");
        result
    };
    state::show(handle);
    result
}

#[tauri::command(async)]
pub fn add(handle: AppHandle, tsugi: State<Tsugi>, mut todo: Todo) -> Result<String, Refused> {
    todo.created = today();
    change(&handle, &tsugi, |folder| board::add(folder, todo, today()))
}

#[tauri::command(async)]
pub fn save(handle: AppHandle, tsugi: State<Tsugi>, id: String, rev: String, todo: Todo) -> Result<(), Refused> {
    change(&handle, &tsugi, |folder| board::save(folder, &id, &rev, todo, today()))
}

/// Asks for the folder. False when nothing was chosen.
#[tauri::command(async)]
pub fn pick_folder(handle: AppHandle, tsugi: State<Tsugi>) -> Result<bool, String> {
    let Some(folder) = handle.dialog().file().blocking_pick_folder() else {
        return Ok(false);
    };
    tsugi.use_folder(folder.into_path().map_err(|e| e.to_string())?)?;
    state::show(&handle);
    Ok(true)
}

#[tauri::command]
pub fn update_now(handle: AppHandle) {
    tray::update_now(&handle);
}
