//! Asks the log server for server problems (see `tsugi_core::servers`): twice a day for all, every 15 minutes for a
//! server that went silent. The password lies in the Windows Credential Manager.

use crate::state::{self, today, Tsugi};
use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use std::io::Read;
use std::time::{Duration, Instant};
use suite_i18n::tr;
use tauri::{AppHandle, Manager, Url};
use tsugi_core::servers::{apply, due, Seen, QUERIES};

const TARGET: &str = "com.datenwissenschaften.tsugi.logs";
const EVERY: Duration = Duration::from_secs(15 * 60);
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// How the checks go, for the settings. The mail reader keeps the same record.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Checks {
    #[serde(skip)]
    pub after: Option<Instant>,
    /// The last check for all problems.
    #[serde(skip)]
    pub full: Option<DateTime<Local>>,
    pub at: Option<DateTime<Local>>,
    pub error: Option<String>,
}

impl Checks {
    /// Whether one of the two daily checks is open.
    pub fn due(&self) -> bool {
        due(self.full.map(|t| t.naive_local()), Local::now().naive_local())
    }

    pub fn finish(&mut self, result: Result<(), String>, full: bool) {
        match result {
            Ok(()) => {
                (self.at, self.error) = (Some(Local::now()), None);
                if full {
                    self.full = self.at;
                }
            }
            Err(e) => self.error = Some(e),
        }
    }
}

/// One check on a thread of its own, when its time has come.
pub fn start(handle: &AppHandle) {
    let tsugi = handle.state::<Tsugi>();
    let all = {
        let mut inner = tsugi.lock();
        let on = !inner.settings.servers.url.is_empty() && inner.board.is_some();
        if !on || inner.servers.after.is_some_and(|at| at > Instant::now()) {
            return;
        }
        inner.servers.after = Some(Instant::now() + EVERY);
        inner.servers.due()
    };
    let handle = handle.clone();
    std::thread::spawn(move || {
        let result = check(&handle, all);
        let tsugi = handle.state::<Tsugi>();
        {
            let mut inner = tsugi.lock();
            inner.servers.finish(result, all);
            inner.read("servers");
        }
        state::show(&handle);
    });
}

fn check(handle: &AppHandle, all: bool) -> Result<(), String> {
    let settings = handle.state::<Tsugi>().lock().settings.clone();
    let (user, password) = login().ok_or_else(|| tr!("the login for the log server is missing"))?;
    let answers = QUERIES
        .iter()
        .map(|q| ask(&settings.servers.url, &user, &password, q))
        .collect::<Result<Vec<_>, _>>()?;
    let seen = Seen::read(&answers, &settings.servers.names)?;
    let tsugi = handle.state::<Tsugi>();
    let mut inner = tsugi.lock();
    // What others changed until now is theirs. The lock keeps the window's own changes apart from these.
    inner.read("file");
    let folder = inner.settings.folder.clone().ok_or_else(|| tr!("choose a folder first"))?;
    apply(&folder, &seen, today(), Utc::now(), all)
}

fn ask(server: &str, user: &str, password: &str, query: &str) -> Result<String, String> {
    let base = Url::parse(server).ok().filter(|u| u.scheme() == "https" && u.host().is_some());
    let mut url = base
        .and_then(|u| u.join("/select/logsql/query").ok())
        .ok_or_else(|| tr!("the address must start with https://"))?;
    url.query_pairs_mut().append_pair("query", query);
    let request = suite_claude::http(Some(Duration::from_secs(60)))
        .get(url.as_str())
        .basic_auth(user, Some(password));
    let answer = request.send().map_err(|_| tr!("the log server can't be reached"))?;
    match answer.status().as_u16() {
        200 => {}
        401 | 403 => return Err(tr!("the log server refused the login")),
        status => return Err(tr!("the log server answered {status}", status = status)),
    }
    let mut text = String::new();
    answer
        .take(MAX_BYTES)
        .read_to_string(&mut text)
        .map_err(|_| tr!("the log server sent an unreadable answer"))?;
    Ok(text)
}

fn entry(user: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new_with_target(TARGET, "Tsugi", user).map_err(|e| e.to_string())
}

fn login() -> Option<(String, String)> {
    let entry = entry("logs").ok()?;
    let password = entry.get_password().ok().filter(|p| !p.is_empty())?;
    Some((entry.get_attributes().ok()?.get("username")?.clone(), password))
}

/// The stored user's name.
pub fn user() -> Option<String> {
    login().map(|(user, _)| user)
}

/// Tries the login and stores it. An empty password means the stored one; an empty address forgets it.
pub fn store(url: &str, user: &str, password: &str) -> Result<(), String> {
    if url.is_empty() {
        return match entry("logs")?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    let stored = login().map(|(_, password)| password).unwrap_or_default();
    let password = if password.is_empty() { &stored } else { password };
    ask(url, user, password, "_time:1m | limit 1")?;
    entry(user)?.set_password(password).map_err(|e| e.to_string())
}
