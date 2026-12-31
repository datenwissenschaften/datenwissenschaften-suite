//! What the window may ask for.

use crate::servers;
use crate::state::{self, today, Tsugi};
use chrono::NaiveDate;
use serde::Serialize;
use std::path::{Path, PathBuf};
use suite_i18n::tr;
use tauri::{AppHandle, State, Url};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tsugi_core::board::{self, Board, Refused, PLACES};
use tsugi_core::links::{self, Link};
use tsugi_core::quests::{quests, Quests};
use tsugi_core::session::session;
use tsugi_core::settings::Settings;
use tsugi_core::todo::{Size, Todo};

#[derive(Serialize)]
pub struct Shown {
    folder: Option<PathBuf>,
    clients: Vec<String>,
    /// The log server's address and user, and how the last check went.
    servers: (String, Option<String>, servers::Checks),
    /// Whether mail is read, and how the last round went.
    mail: (bool, servers::Checks),
    today: NaiveDate,
    places: usize,
    board: Option<Board>,
    /// From every done todo, also those that left the board.
    quests: Option<Quests>,
    /// What a small, a medium and a large one gives.
    rewards: [u32; 3],
    problem: Option<String>,
    /// The waiting version.
    update: Option<String>,
}

#[tauri::command]
pub fn board(handle: AppHandle, tsugi: State<Tsugi>) -> Shown {
    let inner = tsugi.lock();
    Shown {
        folder: inner.settings.folder.clone(),
        clients: inner.settings.clients.clone(),
        servers: (inner.settings.servers.url.clone(), servers::user(), inner.servers.clone()),
        mail: (inner.settings.mail.on, inner.mail.clone()),
        today: today(),
        places: PLACES,
        board: inner.board.clone().map(|b| b.shown(today())),
        quests: inner.board.as_ref().map(|b| quests(b, today())),
        rewards: [Size::Small, Size::Medium, Size::Large].map(Size::xp),
        problem: inner.problem.clone(),
        update: suite_updater::waiting(&handle),
    }
}

/// Changes the folder and reads it again before anything else can, so the log knows it was the person.
fn change<T>(handle: &AppHandle, tsugi: &Tsugi, write: impl FnOnce(&Path) -> Result<T, Refused>) -> Result<T, Refused> {
    let result = {
        let mut inner = tsugi.lock();
        let folder = inner.settings.folder.clone().ok_or_else(|| tr!("choose a folder first"))?;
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
    let folder = Some(folder.into_path().map_err(|e| e.to_string())?);
    let settings = Settings {
        folder,
        ..tsugi.lock().settings.clone()
    };
    tsugi.change_settings(settings)?;
    state::show(&handle);
    Ok(true)
}

/// The names whose notes never go to Claude.
#[tauri::command(async)]
pub fn set_clients(handle: AppHandle, tsugi: State<Tsugi>, clients: Vec<String>) -> Result<(), String> {
    let clients = clients.iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    let settings = Settings {
        clients,
        ..tsugi.lock().settings.clone()
    };
    tsugi.change_settings(settings)?;
    state::show(&handle);
    Ok(())
}

/// The log server. It is asked once before anything is saved.
#[tauri::command(async)]
pub fn set_servers(handle: AppHandle, tsugi: State<Tsugi>, url: String, user: String, password: String) -> Result<(), String> {
    let mut settings = tsugi.lock().settings.clone();
    settings.servers.url = url.trim().trim_end_matches('/').into();
    servers::store(&settings.servers.url, user.trim(), &password)?;
    tsugi.change_settings(settings)?;
    state::show(&handle);
    Ok(())
}

/// Whether new mail becomes proposals. Without a client no mail is read: nothing could be kept from Claude then.
#[tauri::command(async)]
pub fn set_mail(handle: AppHandle, tsugi: State<Tsugi>, on: bool) -> Result<(), String> {
    let mut settings = tsugi.lock().settings.clone();
    if on && settings.clients.is_empty() {
        return Err(tr!("list your clients first, so that their mail is never read"));
    }
    settings.mail.on = on;
    tsugi.change_settings(settings)?;
    state::show(&handle);
    Ok(())
}

/// The files these notes name.
#[tauri::command(async)]
pub fn links(tsugi: State<Tsugi>, notes: String) -> Vec<Link> {
    let folder = tsugi.lock().settings.folder.clone();
    folder.map(|folder| links::links(&folder, &notes)).unwrap_or_default()
}

/// Opens a file as the notes name it; what is no document is shown in its folder.
#[tauri::command(async)]
pub fn open_file(handle: AppHandle, tsugi: State<Tsugi>, text: String) -> Result<(), String> {
    let folder = tsugi.lock().settings.folder.clone();
    let path = folder
        .and_then(|folder| links::find(&folder, &text))
        .ok_or_else(|| tr!("{file} is not there any more", file = text))?;
    let opener = handle.opener();
    if links::opens(&path) {
        opener.open_path(path.display().to_string(), None::<&str>)
    } else {
        opener.reveal_item_in_dir(path)
    }
    .map_err(|e| e.to_string())
}

/// Opens a new Claude session about a quest in the Claude app. The app only fills in the request; the person sends it.
#[tauri::command(async)]
pub fn open_session(handle: AppHandle, tsugi: State<Tsugi>, id: String) -> Result<(), String> {
    let session = {
        let mut inner = tsugi.lock();
        inner.read("file");
        session(&inner.board.clone().unwrap_or_default(), &inner.settings, &id)?
    };
    let folder = session.folder.display().to_string();
    let link = Url::parse_with_params("claude://code/new", [("q", session.prompt.as_str()), ("folder", &folder)]).map_err(|e| e.to_string())?;
    let failed = |e: tauri_plugin_opener::Error| tr!("The Claude app can't be opened: {error}", error = e);
    handle.opener().open_url(link.as_str(), None::<&str>).map_err(failed)
}

#[tauri::command]
pub fn update_now(handle: AppHandle) {
    suite_updater::restart(&handle);
}
