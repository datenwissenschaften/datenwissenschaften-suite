//! Asks Claude Haiku for the German of texts the evidence has only in English (see `yagura_core::translate`), with the
//! API key Tomo's Saga keeps in the Windows Credential Manager. Without a key, or offline, the texts stay English.

use crate::state::Yagura;
use std::time::{Duration, Instant};
use suite_claude::{Claude, API};
use yagura_core::folder::Snapshot;
use yagura_core::translate::{question, schema, wanted, MAX_TOKENS, SYSTEM};

const KEY_TARGET: &str = "com.datenwissenschaften.tomo.saga.anthropic";
/// After a failure, so a wrong key or a text that can't be translated costs one call an hour.
const PAUSE: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
pub struct Translator {
    failed: Option<Instant>,
}

impl Translator {
    /// Translates what is missing. True when there is something new to show.
    pub fn run(&mut self, yagura: &Yagura, snapshot: &Snapshot) -> bool {
        // An unreadable folder must not empty what was already paid for.
        if !suite_i18n::is_german() || snapshot.error.is_some() || self.failed.is_some_and(|at| at.elapsed() < PAUSE) {
            return false;
        }
        let wanted = wanted(snapshot);
        let mut german = yagura.lock().german.clone();
        let mut claude = None;
        let mut changed = !wanted.is_empty() && german.forget(&wanted);
        let mut learned = false;
        self.failed = None;
        loop {
            let asked = german.missing(&wanted);
            if asked.is_empty() {
                break;
            }
            if claude.is_none() {
                claude = client();
            }
            let answer = match &claude {
                Some(c) => c.json(SYSTEM, &question(&asked), schema(), MAX_TOKENS),
                None => Err("no API key".into()),
            };
            let kept = answer.map(|a| german.learn(&asked, &a));
            if kept.as_ref().is_ok_and(|n| *n > 0) {
                (changed, learned) = (true, true);
                continue;
            }
            eprintln!("translation: {}", kept.err().unwrap_or_else(|| "no usable answer".into()));
            self.failed = Some(Instant::now());
            break;
        }
        if changed {
            if let Err(e) = yagura.save_german(&german) {
                eprintln!("{e}");
            }
            yagura.lock().german = german;
        }
        learned
    }
}

fn client() -> Option<Claude> {
    let stored = || keyring::Entry::new_with_target(KEY_TARGET, "Tomo Saga", "anthropic").ok()?.get_password().ok();
    let key = std::env::var("ANTHROPIC_API_KEY").ok().or_else(stored)?.trim().to_string();
    let base = std::env::var("ANTHROPIC_BASE_URL").unwrap_or_else(|_| API.into());
    (!key.is_empty()).then(|| Claude::new(&base, key))
}
