//! The window's calls.

use crate::state::{show, Yagura};
use crate::tray;
use chrono::Utc;
use serde::Serialize;
use std::collections::BTreeMap;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use yagura_core::alerts::Shown;
use yagura_core::names;
use yagura_core::proof::{proof, Proof};
use yagura_core::settings::Settings;
use yagura_core::view::View;

type Res<T> = Result<T, String>;

#[derive(Serialize)]
pub struct Overview {
    /// `null` until the folder was read for the first time.
    view: Option<View>,
    settings: Settings,
    /// Every category with its hours, defaults included.
    expected: BTreeMap<String, u32>,
    /// What each of them is called.
    labels: BTreeMap<String, String>,
    problem: Option<String>,
    /// The new version that waits: what to say, and whether Yagura can restart into it.
    update: Option<(String, bool)>,
}

#[tauri::command]
pub fn overview(handle: AppHandle, yagura: State<Yagura>) -> Overview {
    let inner = yagura.lock();
    let expected = inner.settings.expected();
    Overview {
        view: inner.view(),
        settings: inner.settings.clone(),
        labels: expected.keys().map(|key| (key.clone(), names::category(key))).collect(),
        expected,
        problem: inner.problem.clone(),
        update: suite_updater::waiting(&handle),
    }
}

#[tauri::command]
pub fn settings_set(yagura: State<Yagura>, settings: Settings) -> Res<()> {
    let mut inner = yagura.lock();
    let settings = inner.settings.change(settings, &yagura.config)?;
    yagura.save_settings(&settings)?;
    inner.settings = settings;
    inner.problem = None;
    yagura.refresh();
    Ok(())
}

// Pickers are async commands: a sync command runs on the main thread, which the dialog needs.

#[tauri::command]
pub async fn pick_folder(window: WebviewWindow) -> Option<String> {
    let folder = window.dialog().file().set_parent(&window).blocking_pick_folder();
    folder?.into_path().ok().map(|p| p.display().to_string())
}

#[tauri::command]
pub async fn pick_pdf(window: WebviewWindow) -> Option<String> {
    let file = window.dialog().file().set_parent(&window).add_filter("PDF", &["pdf"]).blocking_pick_file();
    file?.into_path().ok().map(|p| p.display().to_string())
}

/// `shown`: the groups the window showed, one or all of the new ones.
#[tauri::command]
pub async fn alerts_seen(handle: AppHandle, yagura: State<'_, Yagura>, shown: Vec<Shown>) -> Res<()> {
    {
        let mut inner = yagura.lock();
        let groups = inner.view().map(|v| v.all.alerts).unwrap_or_default();
        if !groups.iter().any(|g| shown.iter().any(|s| g.rule == s.rule && g.agent == s.agent)) {
            return Err(suite_i18n::tr!("this alert is no longer in the evidence"));
        }
        let mut seen = inner.seen.clone();
        let reactions = seen.mark_all(&groups, &shown, Utc::now());
        if !reactions.is_empty() {
            yagura.save_seen(&seen)?;
            reactions.iter().for_each(|r| yagura.log(r));
            inner.seen = seen;
        }
    }
    show(&handle);
    Ok(())
}

/// `keys`: the advisories the window showed.
#[tauri::command]
pub async fn advisories_seen(handle: AppHandle, yagura: State<'_, Yagura>, keys: Vec<String>) -> Res<()> {
    {
        let mut inner = yagura.lock();
        let mut seen = inner.seen.clone();
        seen.mark_advisories(keys);
        yagura.save_seen(&seen)?;
        inner.seen = seen;
    }
    show(&handle);
    Ok(())
}

#[tauri::command]
pub fn open_link(handle: AppHandle, url: String) -> Res<()> {
    handle.opener().open_url(yagura_core::link(&url)?, None::<&str>).map_err(|e| e.to_string())
}

/// Shows the evidence behind a deadline or an ISO statement.
#[tauri::command]
pub fn open_proof(handle: AppHandle, yagura: State<Yagura>, key: String) -> Res<()> {
    let settings = yagura.lock().settings.clone();
    let opener = handle.opener();
    match proof(&settings, &key)? {
        Proof::Url(url) => opener.open_url(url, None::<&str>),
        Proof::Folder(folder) => opener.open_path(folder.display().to_string(), None::<&str>),
        Proof::File(file) => opener.reveal_item_in_dir(file),
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_now(handle: AppHandle) {
    tray::update_now(&handle);
}
