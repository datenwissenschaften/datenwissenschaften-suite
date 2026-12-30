//! Has Claude Haiku word the quick notes (see `tsugi_core::draft`), with the API key Tomo's Saga keeps in the Windows
//! Credential Manager. Without a key, or offline, a note keeps the person's words and is tried again later.

use crate::state::{self, today, Tsugi};
use std::time::{Duration, Instant};
use suite_claude::{Claude, API};
use tauri::{AppHandle, Manager};
use tsugi_core::board::{self, Refused};
use tsugi_core::draft::{open, question, schema, worded, MAX_TOKENS, SYSTEM};

const KEY_TARGET: &str = "com.datenwissenschaften.tomo.saga.anthropic";
/// After a failure, so a wrong key or an unusable answer costs few calls.
const PAUSE: Duration = Duration::from_secs(10 * 60);

/// One round over the drafts, on a thread of its own: Claude may take a while, the board must not.
pub fn start(handle: &AppHandle) {
    let tsugi = handle.state::<Tsugi>();
    {
        let mut inner = tsugi.lock();
        let due = inner.words_after.is_none_or(|at| at <= Instant::now());
        let waits = inner.board.as_ref().is_some_and(|b| open(b, &inner.settings).next().is_some());
        if !due || !waits {
            return;
        }
        // Also keeps a second round from starting while this one runs.
        inner.words_after = Some(Instant::now() + PAUSE);
    }
    let handle = handle.clone();
    std::thread::spawn(move || match round(&handle) {
        Ok(()) => {
            handle.state::<Tsugi>().lock().words_after = None;
            handle.state::<Tsugi>().refresh();
        }
        Err(e) => eprintln!("wording: {e}"),
    });
}

fn round(handle: &AppHandle) -> Result<(), String> {
    let tsugi = handle.state::<Tsugi>();
    let (folder, drafts) = {
        let inner = tsugi.lock();
        let drafts: Vec<_> = inner.board.iter().flat_map(|b| open(b, &inner.settings)).cloned().collect();
        (inner.settings.folder.clone().ok_or("no folder")?, drafts)
    };
    let claude = client().ok_or("no API key")?;
    for card in drafts {
        let answer = claude.json(SYSTEM, &question(&card.todo, today()), schema(), MAX_TOKENS)?;
        let todo = worded(&card.todo, answer)?;
        {
            let mut inner = tsugi.lock();
            inner.read("file");
            match board::save(&folder, &card.id, &card.rev, todo, today()) {
                // The person changed the note meanwhile: their words win, and a draft is asked again.
                Ok(()) | Err(Refused::Changed { .. }) => {}
                Err(refused) => return Err(format!("{refused:?}")),
            }
            inner.read("claude");
        }
        state::show(handle);
    }
    Ok(())
}

pub fn client() -> Option<Claude> {
    let stored = || keyring::Entry::new_with_target(KEY_TARGET, "Tomo Saga", "anthropic").ok()?.get_password().ok();
    let key = std::env::var("ANTHROPIC_API_KEY").ok().or_else(stored)?.trim().to_string();
    let base = std::env::var("ANTHROPIC_BASE_URL").unwrap_or_else(|_| API.into());
    (!key.is_empty()).then(|| Claude::new(&base, key))
}
