//! The ISO screen's short statements: one per topic, each with its place in ISO/IEC 27001:2022. A statement says only
//! what current evidence shows. Without evidence it says so, and it never claims conformity.

use crate::contract::Counts;
use crate::handbook::Handbook;
use crate::names;
use crate::view::{Row, Scoped, Sections};
use serde::Serialize;
use suite_i18n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Ok,
    /// Something to do or to look at.
    Warn,
    /// No evidence, or none that is current.
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Statement {
    pub title: String,
    pub reference: String,
    pub verdict: Verdict,
    pub text: String,
    /// What it rests on.
    pub evidence: Vec<Proven>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Proven {
    /// For `proof::proof`.
    pub key: String,
    pub label: String,
}

fn category(key: &str) -> Proven {
    Proven {
        key: key.into(),
        label: names::category(key),
    }
}

/// Collects the sentences of one statement; the worst verdict counts.
struct Draft {
    verdict: Verdict,
    text: Vec<String>,
    evidence: Vec<Proven>,
}

impl Draft {
    fn new() -> Self {
        Self {
            verdict: Verdict::Ok,
            text: Vec::new(),
            evidence: Vec::new(),
        }
    }

    fn say(&mut self, fine: bool, text: String) {
        if !fine && self.verdict == Verdict::Ok {
            self.verdict = Verdict::Warn;
        }
        self.text.push(text);
    }

    /// Names each piece of evidence once.
    fn rests_on(&mut self, proven: Proven) {
        if !self.evidence.iter().any(|e| e.key == proven.key) {
            self.evidence.push(proven);
        }
    }

    fn finish(mut self, title: String, reference: String, stale: bool) -> Statement {
        if self.text.is_empty() {
            self.verdict = Verdict::Unknown;
            self.text.push(tr!("There is no evidence for this yet."));
        } else if stale {
            self.verdict = Verdict::Unknown;
            self.text.push(tr!("The evidence is not current."));
        }
        Statement {
            title,
            reference,
            verdict: self.verdict,
            text: self.text.join(" "),
            evidence: self.evidence,
        }
    }
}

fn any_stale<T>(rows: &[Row<T>]) -> bool {
    rows.iter().any(|r| r.stale)
}

/// `s`: only what is in scope. `alerts_current`: whether the alerts file is there and current.
pub fn statements(s: &Sections, scope: &[Scoped], handbook: Option<&Handbook>, alerts_current: bool) -> Vec<Statement> {
    vec![
        covered(scope),
        monitoring(s, alerts_current),
        weaknesses(s),
        backups(s),
        availability(s),
        encryption(s),
        reviews(s),
        documents(handbook),
    ]
}

fn covered(scope: &[Scoped]) -> Statement {
    let mut d = Draft::new();
    let missing: Vec<&str> = scope.iter().filter(|n| !n.found).map(|n| n.name.as_str()).collect();
    if missing.is_empty() {
        d.say(true, tr!("There is evidence for every item in scope."));
    } else {
        d.say(false, tr!("There is no technical evidence for: {names}.", names = missing.join(", ")));
    }
    d.finish(tr!("Scope"), "4.3".into(), false)
}

fn monitoring(s: &Sections, alerts_current: bool) -> Statement {
    let mut d = Draft::new();
    if !s.agents.is_empty() {
        d.rests_on(category("status/wazuh-agents"));
        let names = |active: bool| {
            let found = s.agents.iter().filter(|r| (r.data.status == "active") == active);
            found.map(|r| r.data.name.as_str()).collect::<Vec<_>>().join(", ")
        };
        let (on, off) = (names(true), names(false));
        if !on.is_empty() {
            d.say(true, tr!("Connected to monitoring: {names}.", names = on));
        }
        if !off.is_empty() {
            d.say(false, tr!("Not connected at the last check: {names}.", names = off));
        }
        if alerts_current {
            d.rests_on(category("status/wazuh-alerts"));
            let open = s.alerts.iter().filter(|g| g.new > 0).count();
            let text = tr!(
                "Kinds of alerts from level 10 in the last 7 days: {count}, not reviewed yet: {open}.",
                count = s.alerts.len(),
                open = open
            );
            d.say(open == 0, text);
        }
    }
    let stale = any_stale(&s.agents) || !alerts_current;
    d.finish(tr!("Logging and monitoring"), "A.8.15, A.8.16".into(), stale)
}

fn weaknesses(s: &Sections) -> Statement {
    let mut d = Draft::new();
    for r in &s.affected {
        d.rests_on(category(&format!("evidence/{}", r.data.category)));
        let count = |name: &str| r.data.counts.get(name).copied();
        let (critical, high) = (count("critical").unwrap_or(0), count("high").unwrap_or(0));
        let text = tr!(
            "{name}: {critical} critical and {high} high.",
            name = r.data.name,
            critical = critical,
            high = high
        );
        // Only what has a fix can be done now; an unknown count of fixes has to be looked at.
        let open = |n: u64, name: &str| if n == 0 { Some(0) } else { count(name) };
        match (open(critical, "critical_fixable"), open(high, "high_fixable")) {
            _ if critical + high == 0 => d.say(true, text),
            (Some(0), Some(0)) => d.say(critical == 0, format!("{text} {}", tr!("The manufacturer offers no fix yet."))),
            (Some(a), Some(b)) => d.say(false, format!("{text} {}", tr!("With a fix: {count}.", count = a + b))),
            _ => d.say(false, format!("{text} {}", tr!("Whether there is a fix is unknown."))),
        }
    }
    d.finish(tr!("Technical vulnerabilities"), "A.8.8".into(), any_stale(&s.affected))
}

fn backups(s: &Sections) -> Statement {
    let mut d = Draft::new();
    let mut stale = false;
    for r in s.findings.iter().filter(|r| r.data.category.starts_with("backup-")) {
        stale |= r.stale;
        d.rests_on(category(&format!("evidence/{}", r.data.category)));
        let flag = |counts: &Counts, name: &str| counts.get(name).copied();
        let name = names::category(&format!("evidence/{}", r.data.category));
        let date = names::date(r.data.date);
        match flag(&r.data.counts, "last_run_failed") {
            Some(0) => d.say(true, tr!("{name}: the last run was successful (evidence of {date}).", name = name, date = date)),
            Some(_) => d.say(false, tr!("{name}: the last run failed (evidence of {date}).", name = name, date = date)),
            None => d.say(false, tr!("{name}: the result of the last run is unknown.", name = name)),
        }
        match flag(&r.data.counts, "restore_test_ok") {
            Some(0) => d.say(false, tr!("The last restore test failed.")),
            Some(_) => d.say(true, tr!("The last restore test was successful.")),
            None => d.say(false, tr!("No restore test is recorded.")),
        }
    }
    d.finish(tr!("Backups"), "A.8.13".into(), stale)
}

fn availability(s: &Sections) -> Statement {
    let mut d = Draft::new();
    for r in &s.monitors {
        d.rests_on(category("status/uptime-monitors"));
        let name = r.data.domain.as_deref().unwrap_or(&r.data.name);
        let month = names::percent(r.data.month_percent);
        if r.data.status == "up" {
            d.say(true, tr!("{name} is reachable, over 30 days {percent}.", name = name, percent = month));
        } else {
            d.say(
                false,
                tr!("{name} is not reported as reachable, over 30 days {percent}.", name = name, percent = month),
            );
        }
    }
    d.finish(tr!("Availability"), "9.1".into(), any_stale(&s.monitors))
}

fn encryption(s: &Sections) -> Statement {
    let mut d = Draft::new();
    let certificates = || s.deadlines.iter().filter(|r| r.data.kind == "certificate");
    for r in certificates() {
        d.rests_on(category("status/calendar"));
        match (r.data.date, &r.data.error) {
            (Some(date), None) if date < r.at.date_naive() => d.say(
                false,
                tr!("The certificate of {name} expired on {date}.", name = r.data.name, date = names::date(date)),
            ),
            (Some(date), None) => d.say(
                true,
                tr!("The certificate of {name} is valid until {date}.", name = r.data.name, date = names::date(date)),
            ),
            _ => d.say(false, tr!("The certificate of {name} could not be checked.", name = r.data.name)),
        }
    }
    let stale = certificates().any(|r| r.stale);
    d.finish(tr!("Encrypted transmission"), "A.8.24".into(), stale)
}

fn reviews(s: &Sections) -> Statement {
    let mut d = Draft::new();
    let own = || s.deadlines.iter().filter(|r| r.data.kind == "isms");
    for r in own() {
        let name = names::deadline(&r.data.name);
        d.rests_on(Proven {
            key: r.data.name.clone(),
            label: name.clone(),
        });
        match r.data.date {
            Some(date) if date < r.at.date_naive() => d.say(false, tr!("{name}: overdue since {date}.", name = name, date = names::date(date))),
            Some(date) => d.say(true, tr!("{name}: due by {date}.", name = name, date = names::date(date))),
            None => d.say(false, tr!("{name}: no date set.", name = name)),
        }
    }
    let stale = own().any(|r| r.stale);
    d.finish(tr!("Audits and reviews"), "9.2, 9.3".into(), stale)
}

fn documents(handbook: Option<&Handbook>) -> Statement {
    let mut d = Draft::new();
    if let Some(book) = handbook {
        d.rests_on(Proven {
            key: "handbook".into(),
            label: tr!("ISMS handbook"),
        });
        if book.error.is_some() || book.build_error.is_some() || book.sources_error.is_some() {
            d.say(false, tr!("The ISMS handbook needs a look."));
        } else if let Some(at) = book.built_at {
            let date = names::date(at.date_naive());
            if book.newer_count > 0 {
                d.say(false, tr!("The ISMS handbook of {date} is older than its sources.", date = date));
            } else {
                d.say(true, tr!("The ISMS handbook of {date} matches its sources.", date = date));
            }
        }
    }
    d.finish(tr!("Documented information"), "7.5".into(), false)
}
