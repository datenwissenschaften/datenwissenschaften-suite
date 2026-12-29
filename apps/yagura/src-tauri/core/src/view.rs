//! What the window and the tray show: every row with its age, the attention list and the certification scope.

use crate::alerts::{group, Group, Seen};
use crate::contract::*;
use crate::folder::{Entry, Snapshot};
use crate::handbook::Handbook;
use crate::iso::{self, Statement};
use crate::names;
use crate::settings::Settings;
use crate::translate::Translations;
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use suite_i18n::tr;

const DEADLINE_DAYS: i64 = 30;
/// Lower alerts are everyday events and are not shown.
pub const ALERT_LEVEL: u64 = 10;

/// A row of a status or evidence file, with when it was collected.
#[derive(Debug, Clone, Serialize)]
pub struct Row<T> {
    pub at: DateTime<Utc>,
    /// Late or dated in the future: not to be trusted as current.
    pub stale: bool,
    #[serde(flatten)]
    pub data: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Fresh,
    Late,
    Future,
    Missing,
    Unreadable,
}

/// One category (or one host's file in it) and how it is doing.
#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub key: String,
    pub label: String,
    pub host: String,
    pub state: State,
    pub at: Option<DateTime<Utc>>,
    pub hours: u32,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Bad,
    Warn,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct Attention {
    pub level: Level,
    pub text: String,
    pub detail: String,
    pub at: Option<DateTime<Utc>>,
    /// The screen with the details.
    pub screen: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Affected {
    pub name: String,
    pub category: String,
    pub label: String,
    pub counts: Counts,
}

#[derive(Debug, Clone, Serialize)]
pub struct Category {
    pub category: String,
    pub label: String,
    pub date: NaiveDate,
    pub counts: Counts,
    /// Newest first.
    pub history: Vec<Day>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Day {
    pub date: NaiveDate,
    pub counts: Counts,
}

/// The rows of every named thing, for all of them or for the certification scope.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Sections {
    pub hosts: Vec<Row<System>>,
    pub mamori: Vec<Row<Mamori>>,
    pub wireguard: Vec<Row<Peer>>,
    pub dns: Vec<Row<Dns>>,
    pub monitors: Vec<Row<Monitor>>,
    /// The monitors of an address as one, with and without `www.`: the worst state and figures count.
    pub addresses: Vec<Row<Monitor>>,
    /// The monitors without an address, such as a backup that reports in.
    pub checks: Vec<Row<Monitor>>,
    pub tools: Vec<Row<Tool>>,
    pub agents: Vec<Row<Agent>>,
    /// Soonest first, undated ones last.
    pub deadlines: Vec<Row<Deadline>>,
    pub alerts: Vec<Group>,
    /// The worst first.
    pub affected: Vec<Row<Affected>>,
    pub findings: Vec<Row<Category>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewAdvisory {
    pub key: String,
    pub new: bool,
    /// False while the text is still the English original.
    pub translated: bool,
    #[serde(flatten)]
    pub advisory: Advisory,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scoped {
    pub name: String,
    /// False when no file mentions it.
    pub found: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub attention: Vec<Attention>,
    pub sources: Vec<Source>,
    pub all: Sections,
    pub iso: Sections,
    pub statements: Vec<Statement>,
    pub scope: Vec<Scoped>,
    pub advisories: Vec<Row<NewAdvisory>>,
    pub handbook: Option<Handbook>,
}

pub fn view(snapshot: &Snapshot, handbook: Option<Handbook>, settings: &Settings, seen: &Seen, german: &Translations, now: DateTime<Utc>) -> View {
    let in_scope = |name: &str| settings.in_scope.iter().any(|s| same(s, name));
    let all = sections(snapshot, settings, seen, now, |_| true, |name| settings.is_company(name));
    let iso = sections(snapshot, settings, seen, now, in_scope, |_| true);
    let mut advisories = Vec::new();
    for (status, stale) in statuses(snapshot, settings, now) {
        let at = status.received_at;
        if let Facts::Advisories(list) = &status.facts {
            advisories.extend(rows(list, at, stale, |_| true).map(|row| {
                let key = format!("{} {}", row.data.url, row.data.title);
                Row {
                    at,
                    stale,
                    data: NewAdvisory {
                        new: !seen.knows_advisory(&key),
                        translated: false,
                        key,
                        advisory: row.data,
                    },
                }
            }));
        }
    }
    let everything = sections(snapshot, settings, seen, now, |_| true, |_| true);
    let names = names(&everything);
    let scope = settings.in_scope.iter().map(|name| Scoped {
        name: name.clone(),
        found: names.iter().any(|n| same(name, n)),
    });
    let mut view = View {
        attention: Vec::new(),
        sources: sources(snapshot, settings, now),
        scope: scope.collect(),
        all,
        iso,
        statements: Vec::new(),
        advisories,
        handbook,
    };
    german.apply(&mut view);
    let alerts_current = view.sources.iter().any(|s| s.key == "status/wazuh-alerts" && s.state == State::Fresh);
    view.statements = iso::statements(&view.iso, &view.scope, view.handbook.as_ref(), alerts_current);
    view.attention = attention(&view, snapshot.error.as_deref(), now);
    view
}

/// Names match whatever their case; a container image also without its tag or digest.
pub(crate) fn same(scope: &str, name: &str) -> bool {
    let untagged = name.split('@').next().unwrap_or(name);
    let image = match untagged.rsplit_once(':') {
        Some((image, tag)) if !tag.contains('/') => image,
        _ => untagged,
    };
    scope.eq_ignore_ascii_case(name) || (name.contains('/') && scope.eq_ignore_ascii_case(image))
}

/// The state of something collected at `at`; `ahead` is how far a clock may run before that is suspicious.
fn state(at: DateTime<Utc>, hours: u32, now: DateTime<Utc>, ahead: Duration) -> State {
    if at - now > ahead {
        State::Future
    } else if hours > 0 && now - at > Duration::hours(2 * i64::from(hours)) {
        State::Late
    } else {
        State::Fresh
    }
}

fn status_state(status: &Status, key: &str, settings: &Settings, now: DateTime<Utc>) -> State {
    state(status.received_at, settings.hours(key), now, Duration::minutes(15))
}

/// Evidence is as old as its date, even when it was delivered just now.
fn evidence_state(evidence: &Evidence, key: &str, settings: &Settings, now: DateTime<Utc>) -> State {
    let day = evidence.date.and_time(NaiveTime::MIN).and_utc();
    // The collector's day may already have begun where UTC's hasn't.
    state(day, settings.hours(key), now, Duration::hours(14))
}

fn statuses<'a>(snapshot: &'a Snapshot, settings: &'a Settings, now: DateTime<Utc>) -> impl Iterator<Item = (&'a Status, bool)> {
    snapshot.entries.iter().filter_map(move |e| match e.content.as_deref() {
        Ok(Content::Status(s)) => Some((s, status_state(s, &e.place.key(), settings, now) != State::Fresh)),
        _ => None,
    })
}

/// Each category's readable evidence, newest first.
fn evidence(snapshot: &Snapshot) -> BTreeMap<&str, Vec<&Evidence>> {
    let mut found: BTreeMap<&str, Vec<&Evidence>> = BTreeMap::new();
    for entry in &snapshot.entries {
        if let Ok(Content::Evidence(e)) = entry.content.as_deref() {
            found.entry(&entry.place.category).or_default().push(e);
        }
    }
    for days in found.values_mut() {
        days.sort_by_key(|e| std::cmp::Reverse(e.date));
    }
    found
}

fn by_address(monitors: &[Row<Monitor>]) -> (Vec<Row<Monitor>>, Vec<Row<Monitor>>) {
    let rank = |status: &str| match status {
        "down" => 3,
        "up" => 1,
        "paused" | "maintenance" => 0,
        _ => 2,
    };
    let (mut addresses, mut checks): (Vec<Row<Monitor>>, _) = (Vec::new(), Vec::new());
    for row in monitors {
        let Some(domain) = &row.data.domain else {
            checks.push(row.clone());
            continue;
        };
        let address = domain.strip_prefix("www.").unwrap_or(domain);
        match addresses.iter_mut().find(|r| r.data.name == address) {
            Some(known) => {
                let (a, b) = (&mut known.data, &row.data);
                if rank(&b.status) > rank(&a.status) {
                    a.status.clone_from(&b.status);
                }
                a.day_percent = a.day_percent.min(b.day_percent);
                a.month_percent = a.month_percent.min(b.month_percent);
                known.stale |= row.stale;
            }
            None => {
                let mut first = row.clone();
                first.data.name = address.into();
                addresses.push(first);
            }
        }
    }
    (addresses, checks)
}

/// Whether a category is the company's. Most hold things of many owners and are filtered row by row; these have one.
fn is_own(category: &str, own: &impl Fn(&str) -> bool) -> bool {
    match category.strip_prefix("mamori-status-") {
        Some(host) => own(host),
        None => !(category == "dns" || category.starts_with("backup-")) || own(category),
    }
}

fn rows<'a, T: Clone + 'a>(list: &'a [T], at: DateTime<Utc>, stale: bool, keep: impl Fn(&T) -> bool + 'a) -> impl Iterator<Item = Row<T>> + 'a {
    list.iter().filter(move |t| keep(t)).map(move |t| Row { at, stale, data: t.clone() })
}

/// `keep`: the names to show. `own`: which servers, monitors and deadlines are the company's.
fn sections(snapshot: &Snapshot, settings: &Settings, seen: &Seen, now: DateTime<Utc>, keep: impl Fn(&str) -> bool, own: impl Fn(&str) -> bool) -> Sections {
    let shown = |name: &str| keep(name) && own(name);
    let mut s = Sections::default();
    let mut alerts = Vec::new();
    for (status, stale) in statuses(snapshot, settings, now) {
        let at = status.received_at;
        match &status.facts {
            Facts::Hosts(x) => s.hosts.extend(rows(x, at, stale, |r| shown(&r.name))),
            Facts::WireGuard(x) => s.wireguard.extend(rows(x, at, stale, |r| shown(&r.name))),
            Facts::Mamori(x) => s.mamori.extend(rows(std::slice::from_ref(x), at, stale, |r| shown(&r.host))),
            Facts::Agents(x) => s.agents.extend(rows(x, at, stale, |r| shown(&r.name))),
            Facts::Monitors(x) => s.monitors.extend(rows(x, at, stale, |r| {
                let either = |f: &dyn Fn(&str) -> bool| f(&r.name) || r.domain.as_deref().is_some_and(f);
                either(&keep) && either(&own)
            })),
            Facts::Dns(x) => s.dns.extend(rows(std::slice::from_ref(x), at, stale, |r| shown(&r.host))),
            Facts::Tools(x) => s.tools.extend(rows(x, at, stale, |r| keep(&r.name))),
            // The ISMS's own deadlines are in scope whatever they are called; security.txt is the company's own.
            Facts::Calendar(x) => s.deadlines.extend(rows(x, at, stale, |r| {
                r.kind == "isms" || keep(&r.name) && (r.kind == "security.txt" || own(&r.name))
            })),
            Facts::Alerts(w) => {
                alerts.extend(w.alerts.iter().filter(|a| a.level >= ALERT_LEVEL && shown(&a.agent)));
            }
            Facts::Advisories(_) => {}
        }
    }
    (s.addresses, s.checks) = by_address(&s.monitors);
    s.alerts = group(alerts.into_iter(), seen);
    s.deadlines.sort_by_key(|r| (r.data.date.is_none(), r.data.date));
    for (category, days) in evidence(snapshot) {
        let latest = days[0];
        let label = names::category(&format!("evidence/{category}"));
        let (at, stale) = (
            latest.received_at,
            evidence_state(latest, &format!("evidence/{category}"), settings, now) != State::Fresh,
        );
        s.affected.extend(latest.targets.iter().filter(|t| shown(&t.name)).map(|t| Row {
            at,
            stale,
            data: Affected {
                name: settings.called(&t.name),
                category: category.into(),
                label: label.clone(),
                counts: t.counts.clone(),
            },
        }));
        // `mamori-status-<host>` belongs to its host.
        if keep(category) && is_own(category, &own) {
            // The totals of a scan count only the targets that are shown.
            let counts = |e: &Evidence| {
                if e.targets.iter().all(|t| own(&t.name)) {
                    return e.counts.clone();
                }
                let mut sum = Counts::new();
                for (name, n) in e.targets.iter().filter(|t| own(&t.name)).flat_map(|t| &t.counts) {
                    *sum.entry(name.clone()).or_default() += n;
                }
                sum
            };
            let day = |e: &&Evidence| Day {
                date: e.date,
                counts: counts(e),
            };
            let data = Category {
                category: category.into(),
                label,
                date: latest.date,
                counts: counts(latest),
                history: days.iter().map(day).collect(),
            };
            s.findings.push(Row { at, stale, data });
        }
    }
    let count = |r: &Row<Affected>, severity: &str| std::cmp::Reverse(r.data.counts.get(severity).copied().unwrap_or(0));
    s.affected.sort_by_key(|r| (count(r, "critical"), count(r, "high")));
    s
}

fn names(all: &Sections) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    names.extend(all.hosts.iter().map(|r| r.data.name.as_str()));
    names.extend(all.mamori.iter().map(|r| r.data.host.as_str()));
    names.extend(all.wireguard.iter().map(|r| r.data.name.as_str()));
    names.extend(all.dns.iter().map(|r| r.data.host.as_str()));
    names.extend(all.agents.iter().map(|r| r.data.name.as_str()));
    names.extend(
        all.monitors
            .iter()
            .flat_map(|r| [Some(r.data.name.as_str()), r.data.domain.as_deref()])
            .flatten(),
    );
    names.extend(all.tools.iter().map(|r| r.data.name.as_str()));
    names.extend(all.deadlines.iter().map(|r| r.data.name.as_str()));
    names.extend(all.alerts.iter().map(|g| g.agent.as_str()));
    names.extend(all.affected.iter().map(|r| r.data.name.as_str()));
    names.extend(all.findings.iter().map(|r| r.data.category.as_str()));
    names
}

/// Every expected or present category and how it is doing.
fn sources(snapshot: &Snapshot, settings: &Settings, now: DateTime<Utc>) -> Vec<Source> {
    if snapshot.error.is_some() {
        return Vec::new();
    }
    let days = evidence(snapshot);
    let present = snapshot.entries.iter().map(|e| e.place.key());
    let keys: BTreeSet<String> = settings.expected().into_keys().chain(present).collect();
    let mut found = Vec::new();
    let own = |name: &str| settings.is_company(name);
    for key in keys {
        if !is_own(key.split_once('/').map_or(&key, |(_, category)| category), &own) {
            continue;
        }
        let hours = settings.hours(&key);
        let source = |state, host: &str, at, detail: String| Source {
            key: key.clone(),
            label: names::category(&key),
            host: host.into(),
            state,
            at,
            hours,
            detail,
        };
        let entries: Vec<&Entry> = snapshot.entries.iter().filter(|e| e.place.key() == key).collect();
        let unreadable: Vec<String> = entries
            .iter()
            .filter_map(|e| Some(format!("{}: {}", e.place.file(), e.content.as_ref().err()?)))
            .collect();
        if let Some(first) = unreadable.first() {
            let detail = if unreadable.len() > 1 {
                tr!("{file} (and {count} more)", file = first, count = unreadable.len() - 1)
            } else {
                first.clone()
            };
            found.push(source(State::Unreadable, "", None, detail));
        }
        for entry in &entries {
            if let Ok(Content::Status(s)) = entry.content.as_deref() {
                if !s.host.is_empty() && !own(&s.host) {
                    continue;
                }
                found.push(source(status_state(s, &key, settings, now), &s.host, Some(s.received_at), String::new()));
            }
        }
        if let Some(latest) = key.strip_prefix("evidence/").and_then(|c| days.get(c)).map(|d| d[0]) {
            let state = evidence_state(latest, &key, settings, now);
            found.push(source(
                state,
                "",
                Some(latest.received_at),
                tr!("dated {date}", date = names::date(latest.date)),
            ));
        }
        if entries.is_empty() && hours > 0 {
            found.push(source(State::Missing, "", None, String::new()));
        }
    }
    found
}

/// The states a host or monitor needs attention in; any other word stays as the evidence has it.
fn state_word(status: &str) -> String {
    match status {
        "down" => tr!("down"),
        "pending" => tr!("pending"),
        other => other.into(),
    }
}

fn attention(view: &View, folder_error: Option<&str>, now: DateTime<Utc>) -> Vec<Attention> {
    let mut found = Vec::new();
    let mut add = |level, screen, at, text: String, detail: &str| {
        found.push(Attention {
            level,
            text,
            detail: detail.into(),
            at,
            screen,
        })
    };
    use Level::{Bad, Info, Warn};
    if let Some(e) = folder_error {
        add(Bad, "settings", None, tr!("The evidence folder can't be read"), e);
    }
    for s in &view.sources {
        let name = if s.host.is_empty() {
            s.label.clone()
        } else {
            tr!("{category} of {host}", category = s.label, host = s.host)
        };
        let text = match s.state {
            State::Fresh => continue,
            // Evidence is written when there is something new, so old evidence doesn't prove a dead collector.
            State::Late if s.key.starts_with("evidence/") => tr!("{name}: the evidence is old", name = name),
            State::Late => tr!("{name}: the evidence is late", name = name),
            State::Future => tr!("{name}: the evidence is dated in the future", name = name),
            State::Missing => tr!("{name}: the evidence is missing", name = name),
            State::Unreadable => tr!("{name}: the evidence can't be read", name = name),
        };
        add(Warn, "overview", s.at, text, &s.detail);
    }
    for g in view.all.alerts.iter().filter(|g| g.new > 0 && g.level >= ALERT_LEVEL) {
        let alert = tr!("{alert} on {agent}", alert = g.description, agent = g.agent);
        let text = if g.new > 1 {
            tr!("{alert} ({count} times)", alert = alert, count = g.new)
        } else {
            alert
        };
        add(
            Bad,
            "alerts",
            Some(g.newest),
            text,
            &tr!("Level {level}, rule {rule}", level = g.level, rule = g.rule),
        );
    }
    for r in &view.all.findings {
        let critical = r.data.counts.get("critical").copied().unwrap_or(0);
        if critical > 0 {
            // Without the count it is unknown whether there is a fix, which is not the same as none.
            let (level, fix) = match r.data.counts.get("critical_fixable") {
                // Nothing can be done yet; the findings screen still shows it.
                Some(0) => continue,
                Some(n) => (Bad, tr!("{count} with a fix", count = n)),
                // nmap only compares version numbers, and distributions fix without a new number.
                None if r.data.category == "nmap" => (Warn, tr!("by version number only, not confirmed")),
                None => (Bad, String::new()),
            };
            add(
                level,
                "findings",
                Some(r.at),
                tr!("{category}: {count} critical", category = r.data.label, count = critical),
                &fix,
            );
        }
    }
    let today = now.date_naive();
    for r in &view.all.deadlines {
        let what = format!("{}: {}", names::deadline(&r.data.name), names::kind(&r.data.kind));
        if let Some(e) = &r.data.error {
            add(Warn, "overview", Some(r.at), tr!("{what} can't be checked", what = what), e);
        } else if let Some(date) = r.data.date {
            match (date - today).num_days() {
                days if days < 0 => add(
                    Bad,
                    "overview",
                    Some(r.at),
                    tr!("{what} overdue", what = what),
                    &tr!("since {date}", date = names::date(date)),
                ),
                days if days <= DEADLINE_DAYS => {
                    // A text of its own because German has a singular here.
                    let text = if days == 1 {
                        tr!("{what} in 1 days", what = what)
                    } else {
                        tr!("{what} in {count} days", what = what, count = days)
                    };
                    add(Warn, "overview", Some(r.at), text, &tr!("on {date}", date = names::date(date)))
                }
                _ => {}
            }
        }
    }
    for r in &view.all.hosts {
        if !matches!(r.data.status.as_str(), "up" | "paused") {
            add(
                Bad,
                "servers",
                Some(r.at),
                tr!("{name} is {state}", name = r.data.name, state = state_word(&r.data.status)),
                "",
            );
        }
    }
    for r in &view.all.monitors {
        if !matches!(r.data.status.as_str(), "up" | "paused" | "maintenance") {
            add(
                Bad,
                "servers",
                Some(r.at),
                tr!("{name} is {state}", name = r.data.name, state = state_word(&r.data.status)),
                r.data.domain.as_deref().unwrap_or(""),
            );
        }
    }
    for r in view.all.tools.iter().filter(|r| !r.data.up) {
        add(
            Bad,
            "servers",
            Some(r.at),
            tr!("{name} is {state}", name = r.data.name, state = tr!("down")),
            &r.data.url,
        );
    }
    for r in &view.all.mamori {
        let (host, updates) = (&r.data.host, r.data.security_updates);
        let text = match (updates > 0, r.data.reboot_required) {
            (true, true) => tr!("{host}: {count} security updates, and it needs a reboot", host = host, count = updates),
            (true, false) => tr!("{host}: {count} security updates", host = host, count = updates),
            (false, true) => tr!("{host} needs a reboot", host = host),
            (false, false) => continue,
        };
        add(Warn, "servers", Some(r.at), text, "");
    }
    let new = view.advisories.iter().filter(|r| r.data.new).count();
    if new > 0 {
        let text = if new > 1 {
            tr!("{count} new advisories", count = new)
        } else {
            tr!("1 new advisory")
        };
        add(Info, "advisories", view.advisories.first().map(|r| r.at), text, "");
    }
    if let Some(book) = &view.handbook {
        if let Some(e) = [&book.error, &book.build_error, &book.sources_error].into_iter().flatten().next() {
            add(Warn, "handbook", None, tr!("The ISMS handbook needs a look"), e);
        } else if book.newer_count > 0 {
            let detail = tr!("{count} newer source files, such as {file}", count = book.newer_count, file = book.newer[0]);
            add(Warn, "handbook", book.built_at, tr!("The ISMS handbook is older than its sources"), &detail);
        }
    }
    found.sort_by_key(|a| a.level);
    found
}
