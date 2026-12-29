//! Runs the Gherkin features in `tests/features` on synthetic folders, at a fixed time.

#[path = "../examples/sample.rs"]
mod sample;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use cucumber::gherkin::Step;
use cucumber::{given, then, when, World};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use yagura_core::alerts::{Reaction, Seen, Shown};
use yagura_core::folder::Reader;
use yagura_core::settings::{self, Settings};
use yagura_core::translate::{self, Translations};
use yagura_core::view::{self, State, View};
use yagura_core::{contract, handbook, link};

fn main() {
    futures::executor::block_on(W::cucumber().fail_on_skipped().run_and_exit("tests/features"));
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct W {
    tmp: TempDir,
    now: DateTime<Utc>,
    reader: Reader,
    settings: Settings,
    seen: Seen,
    german: Translations,
    alerts: Vec<Value>,
    advisories: Vec<Value>,
    before: BTreeMap<PathBuf, Vec<u8>>,
    /// The alert lines on screen.
    shown: Vec<Shown>,
    /// The last lines of the attention log.
    reactions: Vec<Reaction>,
    /// The last link, refused settings or broken file.
    result: Result<String, String>,
}

impl W {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir(tmp.path().join("folder")).unwrap();
        let settings = Settings {
            folder: Some(tmp.path().join("folder")),
            ..Settings::default()
        };
        Self {
            tmp,
            now: "2026-12-28T12:00:00Z".parse().unwrap(),
            reader: Reader::default(),
            settings,
            seen: Seen::default(),
            german: Translations::default(),
            alerts: Vec::new(),
            advisories: Vec::new(),
            before: BTreeMap::new(),
            shown: Vec::new(),
            reactions: Vec::new(),
            result: Ok(String::new()),
        }
    }

    fn root(&self) -> PathBuf {
        self.tmp.path().join("folder")
    }

    fn config(&self, file: &str) -> PathBuf {
        self.tmp.path().join("config").join(file)
    }

    fn view(&mut self) -> View {
        let snapshot = self.reader.read(self.settings.folder.as_deref());
        self.settings.learn(&snapshot);
        let book = handbook::check(&self.settings);
        view::view(&snapshot, book, &self.settings, &self.seen, &self.german, self.now)
    }

    fn attention(&mut self) -> Vec<String> {
        self.view().attention.into_iter().map(|a| a.text).collect()
    }

    fn edit(&self, category: &str, change: impl FnOnce(&mut Value)) {
        let mut facts = sample::healthy(category, self.now);
        change(&mut facts);
        let path = if category == "mamori-status" { "mamori-status/host-a" } else { category };
        sample::status(&self.root(), path, self.now, facts);
    }

    fn deliver_alerts(&self) {
        sample::status(&self.root(), "wazuh-alerts", self.now, sample::wazuh(self.alerts.clone(), self.now));
    }

    fn group(&mut self, rule: &str, agent: &str) -> yagura_core::alerts::Group {
        let groups = self.view().all.alerts;
        groups.into_iter().find(|g| g.rule == rule && g.agent == agent).expect("the group")
    }

    fn mark(&mut self, rule: &str, agent: &str, until: DateTime<Utc>) {
        let group = self.group(rule, agent);
        self.reactions = self.seen.mark(&group, until, self.now).into_iter().collect();
    }
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let files = walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.file_type().is_file());
    files.map(|e| (e.path().to_path_buf(), std::fs::read(e.path()).unwrap())).collect()
}

fn list(text: &str) -> Vec<String> {
    text.split(", ").filter(|t| !t.is_empty()).map(String::from).collect()
}

fn state(view: &View, key: &str, host: &str) -> State {
    let mut found = view.sources.iter().filter(|s| s.key == key && (host.is_empty() || s.host == host));
    found.next().unwrap_or_else(|| panic!("{key} is not listed")).state
}

fn state_named(name: &str) -> State {
    match name {
        "fresh" => State::Fresh,
        "late" => State::Late,
        "future" => State::Future,
        other => panic!("{other}?"),
    }
}

// Reading

#[given("every category has fresh evidence with nothing to worry about")]
fn healthy(w: &mut W) {
    sample::all_healthy(&w.root(), w.now);
}

#[when(expr = "{string} is only half written")]
fn half(w: &mut W, file: String) {
    sample::put(&w.root(), &file, b"{\"v\": 1, \"category\": ");
}

#[when(expr = "{string} has the format version 2")]
fn version(w: &mut W, file: String) {
    rewrite(w, &file, |v| v["v"] = json!(2));
}

#[when(expr = "{string} says {string} is {string}")]
fn wrong_type(w: &mut W, file: String, field: String, value: String) {
    rewrite(w, &file, |v| v["facts"][field] = json!(value));
}

#[when(expr = "{string} says it belongs to category {string}")]
fn wrong_category(w: &mut W, file: String, category: String) {
    rewrite(w, &file, |v| v["category"] = json!(category));
}

#[when(expr = "{string} says it was received at {string}")]
fn wrong_time(w: &mut W, file: String, time: String) {
    rewrite(w, &file, |v| v["received_at"] = json!(time));
}

#[when(expr = "{string} is larger than 2 MB")]
fn too_large(w: &mut W, file: String) {
    rewrite(w, &file, |v| v["padding"] = json!("x".repeat(contract::MAX_BYTES as usize)));
}

fn rewrite(w: &W, file: &str, change: impl FnOnce(&mut Value)) {
    let mut value = serde_json::from_slice(&std::fs::read(w.root().join(file)).unwrap()).unwrap();
    change(&mut value);
    sample::put(&w.root(), file, value.to_string().as_bytes());
}

#[then(expr = "{string} is unreadable: {string}")]
fn unreadable(w: &mut W, key: String, message: String) {
    let source = w.view().sources.into_iter().find(|s| s.key == key).expect("the source");
    assert_eq!(source.state, State::Unreadable);
    assert!(source.detail.contains(&message), "{}", source.detail);
}

#[then(expr = "only {string} is unreadable")]
fn only_unreadable(w: &mut W, key: String) {
    let bad: Vec<_> = w
        .view()
        .sources
        .into_iter()
        .filter(|s| s.state == State::Unreadable)
        .map(|s| (s.key, s.detail))
        .collect();
    assert!(bad.len() == 1 && bad[0].0 == key, "{bad:?}");
}

#[then(expr = "{int} hosts are shown")]
fn hosts_shown(w: &mut W, count: usize) {
    assert_eq!(w.view().all.hosts.len(), count);
}

#[given("the folder also holds unknown fields, an unknown category, a conflicted copy and a file still being uploaded")]
fn unknown(w: &mut W) {
    rewrite(w, "status/dns.json", |v| (v["extra"], v["facts"]["extra"]) = (json!(1), json!([])));
    for file in [
        "status/weather.json",
        "status/hosts (conflicted copy).json",
        "status/hosts.json.part",
        "evidence/trivy/notes.txt",
        "readme.md",
    ] {
        sample::put(&w.root(), file, b"not for Yagura");
    }
}

#[given(expr = "the folder still holds {string} from 90 days ago")]
fn left_over(w: &mut W, file: String) {
    let at = (w.now - Duration::days(90)).to_rfc3339();
    sample::put(
        &w.root(),
        &file,
        json!({ "v": 1, "category": "ciso", "received_at": at, "facts": {} }).to_string().as_bytes(),
    );
}

#[then(expr = "{string} is not listed")]
fn not_listed(w: &mut W, key: String) {
    assert!(w.view().sources.iter().all(|s| s.key != key));
}

#[given("Yagura has read the folder")]
#[when("Yagura reads the folder")]
fn read(w: &mut W) {
    w.before = files(&w.root());
    w.view();
}

#[then("the folder is exactly as before")]
fn unchanged(w: &mut W) {
    assert!(files(&w.root()) == w.before);
}

#[when(expr = "the host {string} goes down")]
fn host_down(w: &mut W, _host: String) {
    w.edit("hosts", |f| f["systems"][0]["status"] = json!("down"));
}

#[when("the folder is removed")]
fn removed(w: &mut W) {
    w.view();
    std::fs::remove_dir_all(w.root()).unwrap();
}

#[when(expr = "evidence links to {string}")]
fn links(w: &mut W, to: String) {
    w.result = link(&to);
}

#[then(regex = "^the link (opens|is refused)$")]
fn link_result(w: &mut W, expected: String) {
    assert_eq!(w.result.is_ok(), expected == "opens", "{:?}", w.result);
}

// Attention

#[then(expr = "attention says {string}")]
fn attention_says(w: &mut W, text: String) {
    let all = w.attention();
    assert!(all.iter().any(|t| t.contains(&text)), "{all:?}");
}

#[then(expr = "attention says only {string}")]
fn attention_says_only(w: &mut W, text: String) {
    let all = w.attention();
    assert!(all.len() == 1 && all[0].contains(&text), "{all:?}");
}

#[then("nothing needs attention")]
fn nothing(w: &mut W) {
    let view = w.view();
    assert!(view.sources.len() >= 15, "nothing was read");
    assert!(view.attention.is_empty(), "{:?}", view.attention);
}

#[given(expr = "a level {int} alert of rule {string} arrives")]
#[when(expr = "a level {int} alert of rule {string} arrives")]
fn alert_arrives(w: &mut W, level: u64, rule: String) {
    w.alerts.push(sample::alert(w.now, level, &rule, "host-a"));
    w.deliver_alerts();
}

#[when(expr = "trivy finds {int} critical weaknesses")]
fn critical(w: &mut W, count: u64) {
    sample::evidence(&w.root(), "trivy", w.now, json!({ "critical": count }), json!([]));
}

#[when(expr = "trivy finds 2 critical weaknesses, {word} of them with a fix")]
fn trivy_fixable(w: &mut W, fixable: String) {
    let mut counts = json!({ "critical": 2 });
    if let Ok(n) = fixable.parse::<u64>() {
        counts["critical_fixable"] = json!(n);
    }
    sample::evidence(&w.root(), "trivy", w.now, counts, json!([]));
}

#[then(expr = "the attention detail is {string}")]
fn attention_detail(w: &mut W, expected: String) {
    let details: Vec<_> = w.view().attention.into_iter().map(|a| a.detail).collect();
    assert_eq!(details, [expected]);
}

#[then(expr = "the findings list the categories {string} and {string}")]
fn finding_categories(w: &mut W, a: String, b: String) {
    let all: Vec<_> = w.view().all.findings.into_iter().map(|r| r.data.category).collect();
    assert!(all.contains(&a) && all.contains(&b), "{all:?}");
}

#[when(regex = r"^the certificate (ends in|ended|can't be checked) ?(\d+|yesterday|)(?: days)?$")]
fn certificate(w: &mut W, how: String, when: String) {
    let days = if when == "yesterday" { -1 } else { when.parse().unwrap_or(0) };
    let now = w.now;
    w.edit("calendar", |f| {
        let row = &mut f["deadlines"][0];
        if how.starts_with("can't") {
            (row["date"], row["error"]) = (Value::Null, json!("timed out"));
        } else {
            row["date"] = json!((now + Duration::days(days)).date_naive());
        }
    });
}

#[when(expr = "the monitor {string} goes down")]
fn monitor_down(w: &mut W, _name: String) {
    w.edit("uptime-monitors", |f| f["monitors"][0]["status"] = json!("down"));
}

#[when(expr = "the tool {string} goes down")]
fn tool_down(w: &mut W, _name: String) {
    w.edit("tools", |f| f["tools"][0]["up"] = json!(false));
}

#[when(expr = "{string} has {int} security updates")]
fn updates(w: &mut W, _host: String, count: u64) {
    w.edit("mamori-status", |f| f["security_updates"] = json!(count));
}

#[when(expr = "{string} waits for a reboot")]
fn reboot(w: &mut W, _host: String) {
    w.edit("mamori-status", |f| f["reboot_required"] = json!(true));
}

#[when(expr = "the advisory {string} is published")]
fn advisory(w: &mut W, title: String) {
    let url = format!("https://advisories.example/{}", w.advisories.len());
    w.advisories
        .insert(0, json!({ "title": title, "url": url, "published": "2026-12-28", "summary": "" }));
    sample::status(&w.root(), "advisories", w.now, json!({ "advisories": w.advisories }));
}

#[when("the advisories are marked seen")]
fn advisories_seen(w: &mut W) {
    let keys: Vec<String> = w.view().advisories.into_iter().map(|r| r.data.key).collect();
    w.seen.mark_advisories(keys);
}

#[given("the sample folder")]
fn sample_folder(w: &mut W) {
    sample::write(w.tmp.path(), w.now);
    w.settings = settings::load(&w.config("settings.json")).0;
}

#[then("every screen has rows")]
fn every_screen(w: &mut W) {
    let v = w.view();
    let a = &v.all;
    let rows = [
        v.attention.len(),
        a.alerts.len(),
        a.hosts.len(),
        a.mamori.len(),
        a.wireguard.len(),
        a.dns.len(),
        a.monitors.len(),
        a.affected.len(),
        a.findings.len(),
        v.iso.hosts.len(),
        v.iso.deadlines.len(),
        v.advisories.len(),
    ];
    assert!(rows.iter().all(|n| *n > 0), "{rows:?}");
    assert_eq!(v.handbook.expect("a handbook").error, None);
}

// Freshness

#[when(expr = "{string} \\(every 1 hour) was received {int} minutes ago")]
fn received(w: &mut W, category: String, minutes: i64) {
    sample::status(&w.root(), &category, w.now - Duration::minutes(minutes), sample::healthy(&category, w.now));
}

#[when(expr = "{string} \\(every 1 hour) was received {int} minutes from now")]
fn received_ahead(w: &mut W, category: String, minutes: i64) {
    received(w, category, -minutes);
}

#[then(regex = r#"^"([^"]+)"(?: of "([^"]+)")? is (fresh|late|future)$"#)]
fn is_state(w: &mut W, key: String, host: String, expected: String) {
    assert_eq!(state(&w.view(), &key, &host), state_named(&expected));
}

#[when(expr = "{string} holds only a report dated {int} days ago, received now")]
fn old_report(w: &mut W, key: String, days: i64) {
    let dir = w.root().join(&key);
    let _ = std::fs::remove_dir_all(&dir); // Not every category is there from the start.
    let category = key.trim_start_matches("evidence/");
    let day = w.now - Duration::days(days);
    sample::evidence(&w.root(), category, day, json!({}), json!([]));
    let file = format!("{key}/{}.json", day.date_naive());
    let now = w.now.to_rfc3339();
    rewrite(w, &file, |v| v["received_at"] = json!(now));
}

#[given(expr = "{string} also has the host {string}, received {int} hours ago")]
fn other_host(w: &mut W, category: String, host: String, hours: i64) {
    let facts = sample::healthy(&category, w.now);
    sample::status(&w.root(), &format!("{category}/{host}"), w.now - Duration::hours(hours), facts);
}

#[when(expr = "{string} is deleted")]
fn deleted(w: &mut W, file: String) {
    std::fs::remove_file(w.root().join(file)).unwrap();
}

#[given(expr = "{string} is set to {int} hours in the settings")]
#[when(expr = "{string} is set to {int} hours in the settings")]
fn set_hours(w: &mut W, key: String, hours: u32) {
    w.settings.expected_hours.insert(key, hours);
}

#[given(expr = "evidence of the category {string} was read once")]
fn read_once(w: &mut W, category: String) {
    sample::evidence(&w.root(), &category, w.now, json!({}), json!([]));
    assert!(w.attention().is_empty());
}

#[when(expr = "the category {string} disappears and Yagura restarts")]
fn disappears(w: &mut W, category: String) {
    std::fs::remove_dir_all(w.root().join("evidence").join(category)).unwrap();
    restart(w);
}

#[given("Yagura restarts")]
#[when("Yagura restarts")]
fn restart(w: &mut W) {
    if !w.config("settings.json").exists() {
        settings::save(&w.config("settings.json"), &w.settings).unwrap();
    }
    settings::save(&w.config("seen.json"), &w.seen).unwrap();
    let (settings, problem) = settings::load(&w.config("settings.json"));
    let (seen, seen_problem) = settings::load(&w.config("seen.json"));
    assert_eq!(seen_problem, None);
    (w.settings, w.seen, w.reader) = (settings, seen, Reader::default());
    w.result = problem.map_or(Ok(String::new()), Err);
}

// Alerts

#[given(regex = r#"^(\d+) alerts? of rule "([^"]+)" on "([^"]+)"(?:, the newest|,) (\d+) hours? ago(?: and one every minute before)?$"#)]
fn alerts_ago(w: &mut W, count: i64, rule: String, agent: String, hours: i64) {
    for i in 0..count {
        w.alerts
            .push(sample::alert(w.now - Duration::hours(hours) - Duration::minutes(i), 10, &rule, &agent));
    }
    w.deliver_alerts();
}

#[given(regex = r#"^1 alert of rule "([^"]+)" on "([^"]+)", dated in (\d+) (days)$"#)]
#[when(regex = r#"^another alert of rule "([^"]+)" on "([^"]+)" arrives, (?:in )?(\d+) (hour ago|minute)$"#)]
fn alert_at(w: &mut W, rule: String, agent: String, amount: i64, unit: String) {
    let offset = match unit.as_str() {
        "days" => Duration::days(amount),
        "minute" => Duration::minutes(amount),
        _ => -Duration::hours(amount),
    };
    w.alerts.push(sample::alert(w.now + offset, 10, &rule, &agent));
    w.deliver_alerts();
}

#[then(expr = "the alerts are {string}")]
fn alerts_are(w: &mut W, expected: String) {
    let groups: Vec<_> = w
        .view()
        .all
        .alerts
        .iter()
        .map(|g| format!("{} {} {}", g.rule, g.agent, g.alerts.len()))
        .collect();
    assert_eq!(groups.join(", "), expected);
}

#[then(expr = "the line \"{word} {word}\" runs from {int} to {int} minutes ago")]
fn line_runs(w: &mut W, rule: String, agent: String, from: i64, to: i64) {
    let g = w.group(&rule, &agent);
    assert_eq!((w.now - g.first, w.now - g.newest), (Duration::minutes(from), Duration::minutes(to)));
}

#[when(expr = "I mark {string} on {string} seen")]
fn mark(w: &mut W, rule: String, agent: String) {
    let newest = w.group(&rule, &agent).newest;
    w.mark(&rule, &agent, newest);
}

#[when(expr = "I mark {string} on {string} seen on a screen that showed only the first")]
fn mark_first(w: &mut W, rule: String, agent: String) {
    let first = w.group(&rule, &agent).first;
    w.mark(&rule, &agent, first);
}

#[then(regex = r#"^"([^"]+)" on "([^"]+)" has (\d+) new alerts?$"#)]
fn new_alerts(w: &mut W, rule: String, agent: String, count: usize) {
    assert_eq!(w.group(&rule, &agent).new, count);
    let shown = w.attention().iter().any(|t| t.contains("Synthetic rule"));
    assert_eq!(shown, count > 0, "attention follows");
}

#[then(expr = "the attention log says {string} on {string} waited {float} hours")]
fn waited(w: &mut W, rule: String, agent: String, hours: f64) {
    let r = w.reactions.first().expect("a log line");
    assert_eq!((&r.rule, &r.agent), (&rule, &agent));
    assert!((r.hours - hours).abs() < 0.01, "{r:?}");
}

#[given("the alerts are on screen")]
fn on_screen(w: &mut W) {
    let shown = |g: yagura_core::alerts::Group| Shown {
        rule: g.rule,
        agent: g.agent,
        until: g.newest,
    };
    w.shown = w.view().all.alerts.into_iter().map(shown).collect();
}

#[when("I mark all seen")]
fn mark_all(w: &mut W) {
    let groups = w.view().all.alerts;
    w.reactions = w.seen.mark_all(&groups, &w.shown, w.now);
}

#[when(expr = "the alerts of rule {string} leave the evidence")]
fn leave(w: &mut W, rule: String) {
    w.alerts.retain(|a| a["rule"] != rule.as_str());
    w.deliver_alerts();
}

#[then(regex = r"^the attention log has (\d+) lines?$")]
fn log_lines(w: &mut W, count: usize) {
    assert_eq!(w.reactions.len(), count);
}

// Findings, scope

#[given(regex = r"^trivy found these targets (today|7 days ago):$")]
fn targets(w: &mut W, step: &Step, when: String) {
    let number = |cell: &str| cell.split(' ').next().unwrap().parse::<u64>().unwrap();
    let rows = &step.table.as_ref().unwrap().rows;
    let targets: Vec<_> = rows
        .iter()
        .map(|r| json!({ "name": r[0], "counts": { "critical": number(&r[1]), "high": number(&r[2]) } }))
        .collect();
    let critical: u64 = rows.iter().map(|r| number(&r[1])).sum();
    let at = w.now - Duration::days(if when == "today" { 0 } else { 7 });
    sample::evidence(&w.root(), "trivy", at, json!({ "critical": critical }), json!(targets));
}

#[then(expr = "the worst targets are {string}")]
fn worst(w: &mut W, expected: String) {
    // "db, app, web": two critical ones, the one with more high ones first.
    assert_eq!(w.view().all.affected.iter().map(|r| r.data.name.clone()).collect::<Vec<_>>(), list(&expected));
}

#[then(expr = "the findings list {string} with {int} critical")]
fn findings(w: &mut W, category: String, count: u64) {
    let v = w.view();
    let row = v.all.findings.iter().find(|r| r.data.category == category).expect("the category");
    assert_eq!(row.data.counts["critical"], count);
    assert_eq!(row.data.date, NaiveDate::from_ymd_opt(2026, 12, 28).unwrap());
}

#[then(expr = "the history of {string} is {string} critical")]
fn history(w: &mut W, category: String, expected: String) {
    let v = w.view();
    let row = v.all.findings.iter().find(|r| r.data.category == category).expect("the category");
    assert_eq!(
        row.data.history.iter().map(|d| d.counts["critical"].to_string()).collect::<Vec<_>>(),
        list(&expected)
    );
}

#[when(expr = "the scope is {string}")]
fn scope(w: &mut W, names: String) {
    w.settings.in_scope = list(&names);
}

#[then(expr = "the ISO screen has the {word} {string}")]
fn iso(w: &mut W, what: String, expected: String) {
    let iso = w.view().iso;
    let names: Vec<String> = match what.as_str() {
        "hosts" => iso.hosts.into_iter().map(|r| r.data.name).collect(),
        "monitors" => iso.monitors.into_iter().map(|r| r.data.name).collect(),
        "targets" => iso.affected.into_iter().map(|r| r.data.name).collect(),
        "deadlines" => iso.deadlines.into_iter().map(|r| r.data.name).collect(),
        "alerts" => iso.alerts.into_iter().map(|g| g.agent).collect(),
        other => panic!("{other}?"),
    };
    assert_eq!(names, list(&expected));
}

#[then(expr = "no evidence mentions {string}")]
fn not_found(w: &mut W, expected: String) {
    let missing: Vec<String> = w.view().scope.into_iter().filter(|s| !s.found).map(|s| s.name).collect();
    assert_eq!(missing, list(&expected));
}

// Company, statements, translations

#[given("these monitors:")]
fn monitors(w: &mut W, step: &Step) {
    let rows = step.table.as_ref().expect("a table").rows.clone();
    let monitor = |r: &Vec<String>| {
        let domain = Some(&r[1]).filter(|d| !d.is_empty());
        json!({ "name": r[0], "domain": domain, "status": r[2], "day_percent": 100.0, "month_percent": r[3].parse::<f64>().unwrap() })
    };
    w.edit("uptime-monitors", |f| f["monitors"] = rows.iter().map(monitor).collect());
}

#[given(expr = "the company is {string}")]
#[when(expr = "the company is {string}")]
fn company(w: &mut W, names: String) {
    w.settings.company = list(&names);
}

#[then(expr = "the shown {word} are {string}")]
fn shown(w: &mut W, what: String, expected: String) {
    let all = w.view().all;
    let names: Vec<String> = match what.as_str() {
        "servers" => all.hosts.into_iter().map(|r| r.data.name).collect(),
        "monitors" => all.monitors.into_iter().map(|r| r.data.name).collect(),
        "checks" => all.checks.into_iter().map(|r| r.data.name).collect(),
        "addresses" => {
            let line = |r: view::Row<yagura_core::contract::Monitor>| format!("{} {} {}", r.data.name, r.data.status, r.data.month_percent);
            all.addresses.into_iter().map(line).collect()
        }
        "deadlines" => all.deadlines.into_iter().map(|r| r.data.name).collect(),
        "targets" => all.affected.into_iter().map(|r| r.data.name).collect(),
        other => panic!("{other}?"),
    };
    assert_eq!(names, list(&expected));
}

#[given(regex = r#"^the backup "([^"]+)" (succeeded|failed) and its restore test (succeeded|failed|is not recorded)$"#)]
#[when(regex = r#"^the backup "([^"]+)" (succeeded|failed) and its restore test (succeeded|failed|is not recorded)$"#)]
fn backup(w: &mut W, name: String, run: String, test: String) {
    let mut counts = json!({ "last_run_failed": u64::from(run == "failed") });
    if test != "is not recorded" {
        counts["restore_test_ok"] = json!(u64::from(test == "succeeded"));
    }
    sample::evidence(&w.root(), &format!("backup-{name}"), w.now, counts, json!([]));
}

#[then(regex = r#"^the ISO statement on "([^"]+)" is (ok|warn|unknown): "(.*)"$"#)]
fn statement(w: &mut W, reference: String, verdict: String, text: String) {
    let all = w.view().statements;
    let s = all.iter().find(|s| s.reference == reference).expect("the statement");
    assert_eq!((format!("{:?}", s.verdict).to_lowercase(), &s.text), (verdict, &text));
}

#[when(expr = "the answer for {string} is {string}")]
fn answer(w: &mut W, english: String, german: String) {
    let snapshot = w.reader.read(w.settings.folder.as_deref());
    let asked = w.german.missing(&translate::wanted(&snapshot));
    let id = asked.iter().position(|t| t.english == english).expect("the text is asked for");
    w.german.learn(
        &asked,
        &json!({ "items": [{ "id": id, "german": german }, { "id": 99, "german": "nobody asked" }] }),
    );
}

#[then(expr = "the advisory reads {string}")]
fn advisory_reads(w: &mut W, title: String) {
    assert_eq!(w.view().advisories[0].data.advisory.title, title);
}

#[then(expr = "{int} texts are still to be translated")]
fn still(w: &mut W, count: usize) {
    let snapshot = w.reader.read(w.settings.folder.as_deref());
    assert_eq!(w.german.missing(&translate::wanted(&snapshot)).len(), count);
}

#[then(expr = "nothing sent for translation holds {string}")]
fn not_sent(w: &mut W, private: String) {
    let snapshot = w.reader.read(w.settings.folder.as_deref());
    let sent = translate::question(&w.german.missing(&translate::wanted(&snapshot)));
    assert!(sent.contains("Synthetic rule") && !sent.contains(&private), "{sent}");
}

#[given(expr = "the evidence for {string} is the folder {string}")]
fn linked_folder(w: &mut W, name: String, folder: String) {
    let folder = w.root().join(folder);
    w.settings.links.insert(name, folder.display().to_string());
}

#[given(expr = "the evidence for {string} is {string}")]
fn linked(w: &mut W, name: String, place: String) {
    w.settings.links.insert(name, place);
}

#[then(expr = "the evidence for {string} opens {string}")]
fn opens(w: &mut W, key: String, expected: String) {
    use yagura_core::proof::{proof, Proof};
    let below = |p: std::path::PathBuf| p.strip_prefix(w.root()).unwrap().display().to_string().replace('\\', "/");
    let found = match proof(&w.settings, &key) {
        Ok(Proof::Url(url)) => url,
        Ok(Proof::Folder(p)) => format!("folder {}", below(p)),
        Ok(Proof::File(p)) => format!("file {}", below(p)),
        Err(_) => "nothing".into(),
    };
    assert_eq!(found, expected);
}

#[then(expr = "the ISO statement on {string} rests on {string}")]
fn rests_on(w: &mut W, reference: String, expected: String) {
    let all = w.view().statements;
    let s = all.iter().find(|s| s.reference == reference).expect("the statement");
    assert_eq!(s.evidence.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), list(&expected));
}

// Handbook and settings

#[given(regex = r#"^the handbook PDF (.+)$"#)]
fn handbook_pdf(w: &mut W, state: String) {
    let dir = w.tmp.path().to_path_buf();
    let whole = sample::pdf(2);
    sample::put(&dir, "isms/policy/access.md", b"# Access\n");
    let written = std::fs::metadata(dir.join("isms/policy/access.md")).unwrap().modified().unwrap();
    let minute = std::time::Duration::from_secs(60);
    let mut built = written + minute;
    let mut content = &whole[..];
    let mut pdf = "handbook.pdf";
    match state.as_str() {
        "is whole and newer than its sources" | "is missing" => {}
        "is only half written" => content = &whole[..whole.len() / 2],
        "has sources that are missing" => std::fs::remove_dir_all(dir.join("isms")).unwrap(),
        "could not be rebuilt" => sample::put(&dir, "ERROR.txt", b"synthetic reason\n"),
        "is older only than what its build wrote" => {
            built = written + minute;
            pdf = "isms/book/output/handbook.pdf";
            for file in ["isms/book/chapters/one.md", "isms/policy/_build/access.md"] {
                sample::put(&dir, file, b"# Generated\n");
                set_modified(&dir.join(file), built + minute);
            }
        }
        _ => built = written - minute,
    }
    sample::put(&dir, pdf, content);
    let pdf = dir.join(pdf);
    set_modified(&pdf, built);
    if state == "is missing" {
        std::fs::remove_file(&pdf).unwrap();
    }
    w.settings.handbook = Some(pdf);
    w.settings.handbook_sources = Some(dir.join("isms"));
    w.settings.handbook_error = Some(dir.join("ERROR.txt"));
}

fn set_modified(file: &Path, at: std::time::SystemTime) {
    std::fs::File::options().write(true).open(file).unwrap().set_modified(at).unwrap();
}

#[then(expr = "the handbook says {string}")]
fn handbook_says(w: &mut W, message: String) {
    let view = w.view();
    let book = view.handbook.unwrap();
    let said = [
        book.error.clone(),
        book.sources_error,
        book.build_error,
        (book.newer_count > 0).then(|| book.newer.join(", ")),
    ];
    let said: Vec<String> = said.into_iter().flatten().collect();
    if message.is_empty() {
        assert!(
            said.is_empty() && book.built_at.is_some() && view.attention.is_empty(),
            "{said:?} {:?}",
            view.attention
        );
        assert_eq!(handbook::load(w.settings.handbook.as_ref().unwrap()).unwrap(), sample::pdf(2));
    } else {
        assert!(said.len() == 1 && said[0].contains(&message), "{said:?}");
        assert_eq!(view.attention.len(), 1, "{:?}", view.attention);
    }
}

#[when(expr = "I set the scope to {string} and {string} to {int} hours")]
fn set_scope(w: &mut W, names: String, key: String, hours: u32) {
    let mut new = w.settings.clone();
    new.in_scope = list(&names);
    new.expected_hours.insert(key, hours);
    w.settings = w.settings.change(new, &w.config("")).unwrap();
}

#[then(expr = "the scope is still {string} and {string} is expected every {int} hours")]
fn scope_still(w: &mut W, names: String, key: String, hours: u32) {
    assert_eq!((w.settings.in_scope.clone(), w.settings.hours(&key)), (list(&names), hours));
}

#[given("the settings file is broken")]
fn broken(w: &mut W) {
    sample::put(w.tmp.path(), "config/settings.json", b"{ \"folder\": ");
}

#[then("Yagura starts with default settings and says the file is broken")]
fn defaults(w: &mut W) {
    assert_eq!(w.settings, Settings::default());
    assert!(w.result.as_ref().unwrap_err().contains("settings.json"));
    assert!(w.config("settings.json.broken").exists());
}

#[when(
    regex = r#"^I set (the folder to one that doesn't exist|the folder to the one that holds Yagura's own files|the handbook to a file that is no PDF|"status/dns" to 9000 hours)$"#
)]
fn bad_setting(w: &mut W, what: String) {
    std::fs::create_dir_all(w.config("")).unwrap();
    let mut new = w.settings.clone();
    match what.as_str() {
        t if t.ends_with("exist") => new.folder = Some(w.tmp.path().join("nowhere")),
        t if t.ends_with("own files") => new.folder = Some(w.tmp.path().to_path_buf()),
        t if t.starts_with("the handbook") => new.handbook = Some(w.tmp.path().join("handbook.exe")),
        _ => {
            new.expected_hours.insert("status/dns".into(), 9000);
        }
    }
    w.result = w.settings.change(new, &w.config("")).map(|_| String::new());
}

#[then(expr = "the settings are refused: {string}")]
fn refused(w: &mut W, why: String) {
    let error = w.result.as_ref().unwrap_err();
    assert!(error.contains(&why), "{error}");
}
