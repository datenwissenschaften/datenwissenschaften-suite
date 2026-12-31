//! Fumi (文, the mail section): every `intervalMinutes` while on, and on *Sort now*, it sorts the Fastmail
//! and iCloud inboxes and forwards new company invoices to Xolo. The rules are the local
//! `%APPDATA%\com.datenwissenschaften.tomo\fumi.toml`, re-read at every run; the logins come from
//! Credential Manager (`logins`). The decisions and both protocols are in `tomo_core::fumi`.

pub mod commands;
pub mod logins;

use crate::state::{lock, Tomo};
use crate::{log, tray, win};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use suite_i18n::tr;
use tauri::{AppHandle, Manager};
use tomo_core::fumi::imap::{self, ImapState};
use tomo_core::fumi::jmap::{self, Jmap};
use tomo_core::fumi::{run, BoxReport, Mailbox, Memory, Options, Outbox, Report, Rules, SentLog, SORTING_STOPPED};

#[derive(Default)]
pub struct Service {
    running: AtomicBool,
    started: AtomicBool,
    on: AtomicBool,
    status: Mutex<Status>,
    memory: Mutex<Memory>,
    imap: Mutex<(u64, ImapState)>,
    last: Mutex<Option<Instant>>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub running: bool,
    /// Local time of the last finished run.
    pub last_run: Option<String>,
    pub report: Option<Report>,
    /// Why the run did not start (no rules file, broken rules).
    pub error: Option<String>,
}

pub fn rules_file(handle: &AppHandle) -> PathBuf {
    handle.path().app_config_dir().unwrap_or_default().join("fumi.toml")
}

pub fn sent_log_file() -> PathBuf {
    crate::saga::index_file().with_file_name("fumi-sent.tsv")
}

/// The rules, or why there are none.
pub fn rules(handle: &AppHandle) -> Result<Rules, String> {
    let file = rules_file(handle);
    let text = std::fs::read_to_string(&file).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            tr!("No rules yet: Fumi needs {file} (see the Tomo README, section Fumi).", file = file.display())
        } else {
            format!("{}: {e}", file.display())
        }
    })?;
    Rules::from_toml(&text)
}

impl Service {
    pub fn status(&self) -> Status {
        let mut s = lock(&self.status).clone();
        s.running = self.running.load(Ordering::SeqCst);
        s
    }

    /// The timer thread starts once; it runs Fumi while the section is on. Switching on runs at once.
    pub fn set_on(&self, handle: &AppHandle, on: bool) {
        if !self.started.swap(true, Ordering::SeqCst) {
            let handle = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(30));
                let tomo = handle.state::<Tomo>();
                let (on, minutes) = {
                    let s = lock(&tomo.settings);
                    (s.sections.fumi, s.fumi.interval_minutes.max(1))
                };
                let due = lock(&tomo.fumi.last).is_none_or(|t| t.elapsed() >= Duration::from_secs(u64::from(minutes) * 60));
                if on && due {
                    run_now(&handle);
                }
            });
        }
        // Only switching on runs at once; other sections' switches call this too.
        if on && !self.on.swap(on, Ordering::SeqCst) {
            run_now(handle);
        }
        self.on.store(on, Ordering::SeqCst);
    }
}

/// Starts a run on its own thread; a second call while one runs does nothing.
pub fn run_now(handle: &AppHandle) {
    let tomo = handle.state::<Tomo>();
    if tomo.fumi.running.swap(true, Ordering::SeqCst) {
        return;
    }
    *lock(&tomo.fumi.last) = Some(Instant::now());
    let handle = handle.clone();
    std::thread::spawn(move || {
        let _hold = suite_updater::hold();
        let service = &handle.state::<Tomo>().fumi;
        let result = run_once(&handle);
        {
            let mut s = lock(&service.status);
            s.last_run = Some(win::local_time().1);
            match result {
                Ok(report) => {
                    s.report = Some(report);
                    s.error = None;
                }
                Err(e) => {
                    log::line(&format!("Fumi: {e}"));
                    s.error = Some(e);
                }
            }
        }
        service.running.store(false, Ordering::SeqCst);
    });
}

fn failed(name: &str, error: String) -> BoxReport {
    BoxReport {
        name: name.into(),
        errors: vec![error],
        ..BoxReport::default()
    }
}

fn run_once(handle: &AppHandle) -> Result<Report, String> {
    let tomo = handle.state::<Tomo>();
    let rules = rules(handle)?;
    let keyword = rules.xolo().map_or("$xolo".to_string(), |x| x.keyword.clone());
    let settings = lock(&tomo.settings).fumi;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut down = Vec::new();

    let mut fastmail = match logins::read(logins::FASTMAIL) {
        Some((_, token)) => Jmap::connect(jmap::SESSION, &token, &keyword)
            .map_err(|e| down.push(failed("Fastmail", e)))
            .ok(),
        None => {
            down.push(failed("Fastmail", tr!("No Fastmail login: Load logins from Vaultwarden in Tomo → Mail.")));
            None
        }
    };
    let state = {
        let mut saved = lock(&tomo.fumi.imap);
        if saved.0 != rules.fingerprint() {
            *saved = (rules.fingerprint(), ImapState::default());
        }
        saved.1
    };
    let account = &rules.config.icloud;
    let (host, port) = (
        if account.host.is_empty() { "imap.mail.me.com" } else { &account.host },
        if account.port == 0 { 993 } else { account.port },
    );
    let mut icloud = match logins::read(logins::ICLOUD) {
        Some((user, password)) => imap::connect(host, port, &user, &password, &keyword, state)
            .map_err(|e| down.push(failed("iCloud", e)))
            .ok(),
        None => {
            down.push(failed("iCloud", tr!("No iCloud login: Load logins from Vaultwarden in Tomo → Mail.")));
            None
        }
    };

    let mut log_file = SentLog::open(sent_log_file())?;
    let mut out = fastmail.clone();
    let mut boxes: Vec<&mut dyn Mailbox> = Vec::new();
    if let Some(f) = fastmail.as_mut() {
        boxes.push(f);
    }
    if let Some(i) = icloud.as_mut() {
        boxes.push(i);
    }
    let opts = Options {
        sort: settings.sort_mail,
        forward: settings.forward_invoices,
        now,
    };
    let mut report = run(
        &rules,
        &mut boxes,
        out.as_mut().map(|o| o as &mut dyn Outbox),
        &mut log_file,
        &mut lock(&tomo.fumi.memory),
        &opts,
    );
    if let Some(i) = icloud {
        lock(&tomo.fumi.imap).1 = i.state();
        i.logout();
    }
    for b in down {
        let at = if b.name == "Fastmail" { 0 } else { report.mailboxes.len() };
        report.mailboxes.insert(at, b);
    }
    summarise(handle, &report, &opts);
    Ok(report)
}

/// One log line per mailbox (counts only), and a notification for what needs Martin.
fn summarise(handle: &AppHandle, report: &Report, opts: &Options) {
    let mut sent = 0;
    for b in &report.mailboxes {
        let moved: usize = b.moved.values().sum();
        let count = |state: &str| b.forwards.iter().filter(|f| f.state == state).count();
        sent += count("sent");
        log::line(&format!(
            "Fumi {}: {} {moved}, {} left, {} sent, {} would send, {} errors",
            b.name,
            if opts.sort { "moved" } else { "would move" },
            b.left,
            count("sent"),
            count("would send"),
            b.errors.len()
        ));
        // The other problems name mails, which don't belong in the log.
        for e in b.errors.iter().filter(|e| e.starts_with(SORTING_STOPPED)) {
            log::line(&format!("Fumi {}: {e}", b.name));
        }
    }
    if let Some(stop) = &report.stopped {
        log::line(&format!("Fumi stopped: {stop}"));
        tray::notify(handle, &tr!("Fumi stopped"), stop);
    } else if sent > 0 {
        let text = if sent == 1 {
            tr!("Sent 1 invoice to Xolo.")
        } else {
            tr!("Sent {count} invoices to Xolo.", count = sent)
        };
        tray::notify(handle, "Fumi", &text);
    }
}

/// Read-only checks against the real mailboxes, run by hand:
/// `cargo test -p tomo --lib fumi::live -- --ignored --nocapture --test-threads 1`.
/// `FUMI_LOAD=1` first loads the logins from Vaultwarden. Moves nothing, flags nothing, sends nothing.
#[cfg(test)]
mod live {
    use super::logins;
    use tomo_core::fumi::imap::{self, ImapState};
    use tomo_core::fumi::jmap::{self, Jmap};
    use tomo_core::fumi::{run, Mailbox, Memory, Options, Outbox, Rules, SentLog};

    fn rules() -> Rules {
        let file = std::path::PathBuf::from(std::env::var("APPDATA").expect("APPDATA")).join(r"com.datenwissenschaften.tomo\fumi.toml");
        Rules::from_toml(&std::fs::read_to_string(file).expect("fumi.toml")).expect("valid rules")
    }

    #[test]
    #[ignore = "needs the real logins and network"]
    fn dry_run() {
        let rules = rules();
        if std::env::var("FUMI_LOAD").is_ok() {
            println!("{}", logins::load_from_vault(&rules.config).expect("loaded"));
        }
        let keyword = rules.xolo().map_or("$xolo".to_string(), |x| x.keyword.clone());
        let (_, token) = logins::read(logins::FASTMAIL).expect("a Fastmail login");
        let (user, password) = logins::read(logins::ICLOUD).expect("an iCloud login");
        let mut fm = Jmap::connect(jmap::SESSION, &token, &keyword).expect("Fastmail login");
        println!("Fastmail login ok");
        let mut ic = imap::connect("imap.mail.me.com", 993, &user, &password, &keyword, ImapState::default()).expect("iCloud login");
        println!("iCloud login ok");
        let mut out = fm.clone();
        let mut boxes: [&mut dyn Mailbox; 2] = [&mut fm, &mut ic];
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        let opts = Options {
            sort: false,
            forward: false,
            now,
        };
        // A preview against the real cutoff, and one from 2026-10-01 to see what the vendor rules catch.
        let mut log = SentLog::memory();
        let report = run(&rules, &mut boxes, Some(&mut out as &mut dyn Outbox), &mut log, &mut Memory::default(), &opts);
        for b in &report.mailboxes {
            println!("== {}: {} left in the inbox", b.name, b.left);
            for (folder, n) in &b.moved {
                println!("   would move {n} to {folder}");
            }
            for f in &b.forwards {
                println!("   {} {} | {} | {}: {} [{}]", f.date, f.from, f.subject, f.state, f.vendor, f.parts.join(", "));
            }
            for e in &b.errors {
                println!("   error: {e}");
            }
        }
        assert!(report.stopped.is_none());
        let file = std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join(r"com.datenwissenschaften.tomo\fumi.toml");
        let text = std::fs::read_to_string(file).unwrap();
        let since = rules.xolo().map(|x| x.since.clone()).unwrap_or_default();
        let early = Rules::from_toml(&text.replace(&format!("since = \"{since}\""), "since = \"2026-10-01\"")).unwrap();
        let opts = Options {
            now: tomo_core::fumi::day("2026-11-15").unwrap(),
            ..opts
        };
        let report = run(
            &early,
            &mut boxes,
            Some(&mut out as &mut dyn Outbox),
            &mut SentLog::memory(),
            &mut Memory::default(),
            &opts,
        );
        for b in &report.mailboxes {
            println!(
                "== {} preview from 2026-10-01: {} would send",
                b.name,
                b.forwards.iter().filter(|f| f.state == "would send").count()
            );
            for f in &b.forwards {
                println!("   {} {} | {} | {}: {} [{}]", f.date, f.from, f.subject, f.state, f.vendor, f.parts.join(", "));
            }
        }
        ic.logout();
    }
}
