//! The Saga window's and the Saga tab's calls. The API key goes in, but never comes back out.

use super::{forget_key, has_key, home, index_file, store_key, toggle, update, Status, LABEL};
use crate::state::{self, lock, Tomo};
use crate::win;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};
use tomo_core::saga::{self, extract::Tesseract, Found, Hit, Index, Turn};
use tomo_core::settings::SagaSettings;

type Res<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    settings: SagaSettings,
    root: String,
    has_key: bool,
    key_target: &'static str,
    tesseract: bool,
    index_file: String,
    status: Status,
}

#[tauri::command]
pub fn saga_overview(tomo: State<Tomo>) -> Overview {
    let settings = lock(&tomo.settings).saga.clone();
    Overview {
        root: settings.root(&home()).to_string_lossy().into_owned(),
        settings,
        has_key: has_key(),
        key_target: super::KEY_TARGET,
        tesseract: Tesseract::find().is_some(),
        index_file: index_file().to_string_lossy().into_owned(),
        status: tomo.saga.status(),
    }
}

/// Runs blocking work (SQLite, Claude over blocking HTTP) off the async runtime, which must not block.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// Plans, searches and ranks. async: Claude takes a second or two, the window must not freeze.
#[tauri::command]
pub async fn saga_find(handle: AppHandle, question: String, history: Vec<Turn>) -> Res<Found> {
    let today = win::local_time().1[..10].to_string();
    blocking(move || {
        let tomo = handle.state::<Tomo>();
        let (exclude, never) = {
            let saga = &lock(&tomo.settings).saga;
            (saga.exclude_from_claude.clone(), saga.never_index(&home()))
        };
        let embedder = lock(&tomo.saga.embedder).clone();
        let (index, claude) = (Index::open(&index_file())?, super::claude());
        let tools = saga::Tools {
            index: &index,
            claude: claude.as_ref(),
            embedder: embedder.as_deref().map(|e| e as &dyn saga::Embedder),
            plans: &tomo.saga.plans,
            exclude: &exclude,
            never_index: &never,
        };
        Ok(saga::find(&tools, question.trim(), &history, &today))
    })
    .await
}

#[derive(Clone, Serialize)]
struct Delta<'a> {
    id: u32,
    text: &'a str,
}

/// Streams the answer as `search:delta` events tagged with the thread entry `id`, then returns the
/// sources its `[n]` citations point to.
#[tauri::command]
pub async fn saga_answer(handle: AppHandle, tomo: State<'_, Tomo>, id: u32, question: String, hits: Vec<Hit>, history: Vec<Turn>) -> Res<Vec<Hit>> {
    // The page may still hold hits found before a folder became never-indexed: those never go to Claude either.
    let exclude = {
        let saga = &lock(&tomo.settings).saga;
        [saga.exclude_from_claude.clone(), saga.never_index(&home())].concat()
    };
    blocking(move || {
        let claude = super::claude().ok_or("Claude is not set up: add the API key in Tomo → Saga.")?;
        saga::answer(&claude, question.trim(), &hits, &history, &exclude, &mut |text| {
            let _ = handle.emit_to(LABEL, "saga:delta", Delta { id, text });
        })
    })
    .await
}

/// Opens a hit in Kami at its page. Only PDFs under the search folder open: the path comes from the page.
#[tauri::command]
pub fn saga_open(tomo: State<Tomo>, path: String, page: u32) -> Res<()> {
    let root = lock(&tomo.settings).saga.root(&home());
    let file = std::fs::canonicalize(&path).map_err(|_| format!("{path} is gone"))?;
    let inside = std::fs::canonicalize(&root).is_ok_and(|r| file.starts_with(r));
    if !inside || !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return Err("Only PDFs in Saga's folder open from here.".into());
    }
    let kami = std::env::var_os("TOMO_KAMI_EXE").map(PathBuf::from).unwrap_or_else(|| {
        let local = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
        local.join(r"Kami\DatenwissenschaftenKami.exe")
    });
    std::process::Command::new(&kami)
        .args(saga::kami_args(Path::new(&path), page.max(1)))
        .spawn()
        .map(drop)
        .map_err(|e| format!("Kami did not start ({}): {e}", kami.display()))
}

#[tauri::command]
pub async fn saga_settings_set(handle: AppHandle, root: String, exclude_from_claude: Vec<String>, exclude_from_index: Vec<String>) -> Res<()> {
    let clean = |folders: Vec<String>| folders.into_iter().map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect();
    state::set_saga(
        &handle,
        SagaSettings {
            root: root.trim().to_string(),
            exclude_from_claude: clean(exclude_from_claude),
            exclude_from_index: clean(exclude_from_index),
        },
    )?;
    update(&handle);
    Ok(())
}

#[tauri::command]
pub fn saga_key_set(key: String) -> Res<()> {
    store_key(&key)
}

#[tauri::command]
pub fn saga_key_forget() -> Res<()> {
    forget_key()
}

#[tauri::command]
pub fn saga_reindex(handle: AppHandle) {
    update(&handle);
}

#[tauri::command]
pub fn saga_toggle(handle: AppHandle) {
    toggle(&handle);
}
