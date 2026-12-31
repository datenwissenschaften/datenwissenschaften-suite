//! Reads new mail twice a day (see `tsugi_core::mail`), with the logins Tomo's Fumi keeps in the Windows Credential
//! Manager. Read only: nothing is moved, marked or sent. The first round only notes where to begin.

use crate::state::{self, settings_file, today, Tsugi};
use crate::wording;
use chrono::Utc;
use std::time::{Duration, Instant};
use suite_i18n::tr;
use suite_mail::jmap::{self, Jmap};
use suite_mail::{imap, Letter, Mailbox};
use tauri::{AppHandle, Manager};
use tsugi_core::mail::{schema, Memory, Reader, MAX_TOKENS, SYSTEM};

const FASTMAIL: &str = "com.datenwissenschaften.tomo.fumi.fastmail";
const ICLOUD: &str = "com.datenwissenschaften.tomo.fumi.icloud";
/// `Mailbox::recent` leaves out mail with a keyword; no mail has this one.
const KEYWORD: &str = "$tsugi";
/// A round that failed is tried again after this time.
const PAUSE: Duration = Duration::from_secs(60 * 60);
/// Mail can arrive late in a folder: read a little again, what is known is skipped.
const OVERLAP: i64 = 6 * 3600;

pub fn start(handle: &AppHandle) {
    let tsugi = handle.state::<Tsugi>();
    {
        let mut inner = tsugi.lock();
        let on = inner.settings.mail.on && !inner.settings.clients.is_empty() && inner.board.is_some();
        if !on || !inner.mail.due() || inner.mail.after.is_some_and(|at| at > Instant::now()) {
            return;
        }
        inner.mail.after = Some(Instant::now() + PAUSE);
    }
    let handle = handle.clone();
    std::thread::spawn(move || {
        let _hold = suite_updater::hold();
        let result = round(&handle);
        {
            let tsugi = handle.state::<Tsugi>();
            let mut inner = tsugi.lock();
            inner.mail.finish(result, true);
            inner.read("mail");
        }
        state::show(&handle);
    });
}

/// Both mailboxes; one that fails doesn't stop the other.
fn round(handle: &AppHandle) -> Result<(), String> {
    let settings = handle.state::<Tsugi>().lock().settings.clone();
    let folder = settings.folder.clone().ok_or_else(|| tr!("choose a folder first"))?;
    let file = settings_file()?.with_file_name("mail.json");
    let mut memory = Memory::load(&file)?;
    let claude = wording::client().ok_or_else(|| tr!("the API key is missing (Tomo → Saga)"))?;
    let logins: Vec<_> = [("Fastmail", FASTMAIL), ("iCloud", ICLOUD)]
        .into_iter()
        .filter_map(|(name, target)| Some((name, login(target)?)))
        .collect();
    if logins.is_empty() {
        return Err(tr!("the mail logins are missing (Tomo → Mail)"));
    }
    let own: Vec<String> = logins.iter().map(|(_, (user, _))| user.clone()).collect();
    let reader = Reader {
        folder: &folder,
        settings: &settings,
        own: &own,
        today: today(),
    };
    let mut ask = |question: &str| claude.json(SYSTEM, question, schema(), MAX_TOKENS);
    let mut errors = Vec::new();
    for (name, (user, secret)) in &logins {
        let read = open(name, user, secret).and_then(|mut mailbox| read(mailbox.as_mut(), &reader, &mut memory, &mut ask));
        if let Err(e) = read {
            errors.push(format!("{name}: {e}"));
        }
        memory.save(&file)?;
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn open(name: &str, user: &str, secret: &str) -> Result<Box<dyn Mailbox>, String> {
    Ok(if name == "Fastmail" {
        Box::new(Jmap::connect(jmap::SESSION, secret, KEYWORD)?)
    } else {
        Box::new(imap::connect("imap.mail.me.com", 993, user, secret, KEYWORD, Default::default())?)
    })
}

/// The new mail of one mailbox, the oldest first, so a round that stops goes on at the same place.
fn read(mailbox: &mut dyn Mailbox, reader: &Reader, memory: &mut Memory, ask: &mut dyn FnMut(&str) -> Result<serde_json::Value, String>) -> Result<(), String> {
    let (name, begun) = (mailbox.name().to_string(), Utc::now().timestamp());
    let Some(until) = memory.until.get(&name).copied() else {
        memory.until.insert(name, begun);
        return Ok(());
    };
    // Nothing from before the reader was turned on: the overlap must not reach behind the first round.
    let first = *memory.since.entry(name.clone()).or_insert(until);
    let mut headers = mailbox.recent((until - OVERLAP).max(first))?;
    headers.sort_by_key(|h| h.received);
    for header in headers {
        // A mail that can't be taken apart is no reason to stop.
        if let Some(letter) = Letter::parse(&mailbox.raw(&header.id)?) {
            reader.read(&letter, &header.folder, memory, ask)?;
        }
        memory.until.insert(name.clone(), header.received.min(begun));
    }
    memory.until.insert(name, begun);
    Ok(())
}

/// The account's name and secret.
fn login(target: &str) -> Option<(String, String)> {
    let entry = keyring::Entry::new_with_target(target, "Tomo Fumi", "fumi").ok()?;
    let secret = entry.get_password().ok().filter(|s| !s.trim().is_empty())?;
    let user = entry.get_attributes().ok().and_then(|a| a.get("username").cloned()).unwrap_or_default();
    Some((user, secret.trim().into()))
}
