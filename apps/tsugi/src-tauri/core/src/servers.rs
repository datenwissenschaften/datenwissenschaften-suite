//! Server problems from the systemd journals in a VictoriaLogs server. A problem is a service that fails or a server
//! that went silent, and it has one todo. Only names, counts and times are taken from the logs, never a log line:
//! strangers can write those.

use crate::board::{self, Board, Card, Refused};
use crate::todo::{Area, Column, Todo, Who};
use chrono::{DateTime, Days, Duration, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use suite_i18n::tr;

/// Failures per hour, the last success of each service, and when each server was last heard.
pub const QUERIES: [&str; 3] = [
    r#"_time:8d SYSLOG_IDENTIFIER:systemd "Failed with result" | extract "<unit>: Failed with result" from _msg | filter unit:~"[.](service|timer|socket)$" | stats by (_time:1h, _HOSTNAME, unit) count() n, max(_time) last"#,
    r#"_time:8d SYSLOG_IDENTIFIER:systemd _msg:~"^(Finished|Started) " | extract_regexp "^(?:Finished|Started) (?P<unit>[^ ]+)" from _msg | filter unit:~"[.](service|timer|socket)$" | stats by (_HOSTNAME, unit) max(_time) last"#,
    r#"_time:8d | stats by (_HOSTNAME) max(_time) last"#,
];
/// Shortly before Claude works on the list.
const CHECKS: [(u32, u32); 2] = [(7, 45), (14, 45)];
const SILENT: Duration = Duration::hours(1);
const DAY: Duration = Duration::hours(24);
/// A service that failed and never ran again may be gone on purpose: older failures are no news.
const NEWS: Duration = Duration::days(3);
/// This many failures, or hours of a day with one, are no accident.
const OFTEN: u64 = 3;
/// A problem that returns within this time gets its old todo back.
const SAME: Days = Days::new(7);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Servers {
    /// The log server's origin. Empty: servers are not watched.
    pub url: String,
    /// What to call a server that logs under another name.
    pub names: BTreeMap<String, String>,
}

/// Whether one of the two daily checks is open: none was made since its time.
pub fn due(last: Option<NaiveDateTime>, now: NaiveDateTime) -> bool {
    let times = CHECKS.iter().filter_map(|(h, m)| NaiveTime::from_hms_opt(*h, *m, 0));
    let slot = times.map(|t| now.date().and_time(t)).filter(|t| *t <= now).max();
    let slot = slot.unwrap_or_else(|| (now.date() - Days::new(1)).and_hms_opt(CHECKS[1].0, CHECKS[1].1, 0).unwrap_or(now));
    last.is_none_or(|l| l < slot)
}

#[derive(Debug, Clone, Copy)]
struct Failures {
    hour: DateTime<Utc>,
    count: u64,
    last: DateTime<Utc>,
}

/// What the logs say, by `server/service` and by server.
#[derive(Debug, Default)]
pub struct Seen {
    failures: BTreeMap<String, Vec<Failures>>,
    worked: BTreeMap<String, DateTime<Utc>>,
    heard: BTreeMap<String, DateTime<Utc>>,
}

/// One problem; without a service it is a silent server.
#[derive(Debug, PartialEq)]
struct Problem {
    key: String,
    count: Option<u64>,
    last: DateTime<Utc>,
}

fn is_name(text: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || "@:._-\\".contains(c);
    !text.is_empty() && text.len() <= 100 && text.chars().all(plain)
}

impl Seen {
    /// Reads the answers to [`QUERIES`].
    pub fn read(answers: &[String], names: &BTreeMap<String, String>) -> Result<Seen, String> {
        let mut seen = Seen::default();
        for (at, answer) in answers.iter().enumerate() {
            for line in answer.lines().filter(|l| !l.trim().is_empty()) {
                let row: Value = serde_json::from_str(line).map_err(|_| tr!("the log server sent an unreadable answer"))?;
                let text = |key: &str| row[key].as_str().unwrap_or_default();
                let time = |key: &str| text(key).parse::<DateTime<Utc>>().ok();
                let (host, unit) = (text("_HOSTNAME"), text("unit"));
                let server = names.get(host).map_or(host, String::as_str);
                let Some(last) = time("last").filter(|_| is_name(server) && (at == 2 || is_name(unit))) else {
                    continue;
                };
                let key = format!("{server}/{unit}");
                let newest = |times: &mut BTreeMap<String, DateTime<Utc>>, key: String| {
                    let known = times.entry(key).or_insert(last);
                    *known = last.max(*known);
                };
                match at {
                    0 => seen.failures.entry(key).or_default().push(Failures {
                        hour: time("_time").unwrap_or(last),
                        count: text("n").parse().unwrap_or(1),
                        last,
                    }),
                    1 => newest(&mut seen.worked, key),
                    _ => newest(&mut seen.heard, server.into()),
                }
            }
        }
        Ok(seen)
    }

    /// The problem behind `key`, looking only at what happened after `after`.
    fn problem(&self, key: &str, after: DateTime<Utc>, now: DateTime<Utc>) -> Option<Problem> {
        let problem = |count, last| Problem { key: key.into(), count, last };
        if let Some(heard) = self.heard.get(key) {
            return (*heard > after && now - *heard > SILENT).then(|| problem(None, *heard));
        }
        let failures: Vec<_> = self.failures.get(key)?.iter().filter(|f| f.last > after).collect();
        let last = failures.iter().map(|f| f.last).max()?;
        let sum = |of: &[&Failures]| of.iter().map(|f| f.count).sum::<u64>();
        let day: Vec<_> = failures.iter().copied().filter(|f| now - f.last < DAY).collect();
        let hours: BTreeSet<_> = day.iter().map(|f| f.hour).collect();
        let worked = self.worked.get(key).copied().unwrap_or(DateTime::<Utc>::MIN_UTC);
        let open: Vec<_> = failures.iter().copied().filter(|f| f.last > worked).collect();
        let lasting = open.iter().map(|f| f.last).min().is_some_and(|first| now - first >= SILENT);
        let broken = now - last < NEWS && (sum(&open) >= OFTEN || lasting);
        let count = if day.is_empty() { sum(&open) } else { sum(&day) };
        (broken || hours.len() as u64 >= OFTEN).then(|| problem(Some(count), last))
    }

    /// It works again: a service for a day without a failure, a server as soon as it is heard.
    fn healed(&self, key: &str, now: DateTime<Utc>) -> bool {
        if let Some(heard) = self.heard.get(key) {
            return now - *heard <= SILENT;
        }
        let failed = self.failures.get(key).and_then(|f| f.iter().map(|f| f.last).max());
        let worked = self.worked.get(key);
        worked.is_some_and(|w| failed.is_none_or(|f| *w > f && now - f >= DAY))
    }
}

impl Problem {
    fn todo(&self, today: NaiveDate) -> Todo {
        let (title, notes) = match self.key.split_once('/') {
            Some((server, unit)) => (
                tr!(
                    "{service} keeps failing on {server}",
                    service = unit.trim_end_matches(".service"),
                    server = server
                ),
                tr!(
                    "Done after a day without a failure. Log on {server}: `journalctl -u {unit}`",
                    server = server,
                    unit = unit
                ),
            ),
            None => (
                tr!("{server} sends no logs", server = self.key),
                tr!("Done when {server} sends logs again.", server = self.key),
            ),
        };
        let mut todo = Todo {
            title,
            column: Column::Ready,
            who: Who::Claude,
            area: Area::Server,
            source: "server".into(),
            created: today,
            size: None,
            due: None,
            from: None,
            waiting_for: None,
            approval: None,
            done: None,
            rejected: None,
            notes,
            other: Default::default(),
        };
        self.count_in(&mut todo);
        todo
    }

    fn last(&self) -> String {
        self.last.to_rfc3339_opts(SecondsFormat::Secs, true)
    }

    fn count_in(&self, todo: &mut Todo) {
        todo.other.insert("problem".into(), self.key.clone());
        todo.other.insert("last".into(), self.last());
        if let Some(count) = self.count {
            todo.other.insert("count".into(), count.to_string());
        }
    }
}

/// Nobody worked on it or changed it, so Tsugi may close it.
fn untouched(card: &Card) -> bool {
    let todo = &card.todo;
    let ours = todo.column == Column::Ready && todo.who == Who::Claude && todo.approval.is_none();
    ours && !todo.other.contains_key("claimed") && todo.notes.lines().count() <= 1
}

/// Brings the todos in line with what was seen. Only silent servers are urgent; everything else waits for a check
/// where `all` is set.
pub fn apply(folder: &Path, seen: &Seen, today: NaiveDate, now: DateTime<Utc>, all: bool) -> Result<(), String> {
    if seen.heard.values().all(|heard| now - *heard > SILENT) {
        return Err(tr!("the log server gets no logs"));
    }
    let board = Board::read(folder)?;
    let keys: BTreeSet<&String> = seen.failures.keys().chain(seen.heard.keys()).collect();
    for key in keys {
        let cards = board.cards.iter().filter(|c| c.todo.other.get("problem") == Some(key));
        // The open one, else the one done last.
        let card = cards.max_by_key(|c| (c.todo.done.is_none(), c.todo.done));
        if card.is_some_and(|c| c.todo.rejected.is_some()) {
            continue;
        }
        let closed = card.filter(|c| c.todo.column == Column::Done);
        // What failed before the todo was finished is what was repaired.
        let after = closed.map_or(DateTime::<Utc>::MIN_UTC, |c| changed(folder, &c.id));
        let problem = seen.problem(key, after, now);
        if !all && problem.as_ref().is_none_or(|p| p.count.is_some()) {
            continue;
        }
        let result = match (card, problem) {
            (None, Some(p)) => board::add(folder, p.todo(today), today).map(drop),
            (Some(c), Some(p)) if closed.is_none() => {
                let mut todo = c.todo.clone();
                p.count_in(&mut todo);
                let news = todo.other.get("last") != c.todo.other.get("last");
                if news {
                    board::save(folder, &c.id, &c.rev, todo, today)
                } else {
                    Ok(())
                }
            }
            (Some(c), Some(p)) if c.todo.done.is_some_and(|day| day + SAME >= today) => {
                let mut todo = c.todo.clone();
                p.count_in(&mut todo);
                (todo.column, todo.approval) = (Column::Ready, None);
                todo.notes = format!("{}\n\n{}", todo.notes, tr!("It is back ({day}).", day = today)).trim().into();
                board::save(folder, &c.id, &c.rev, todo, today)
            }
            (Some(_), Some(p)) => board::add(folder, p.todo(today), today).map(drop),
            (Some(c), None) if closed.is_none() && untouched(c) && seen.healed(key, now) => {
                let mut todo = c.todo.clone();
                todo.column = Column::Done;
                todo.notes = format!("{}\n\n{}", todo.notes, tr!("It works again without help.")).trim().into();
                board::save(folder, &c.id, &c.rev, todo, today)
            }
            _ => Ok(()),
        };
        match result {
            // Someone writes in it right now: the next check tries again.
            Ok(()) | Err(Refused::Changed { .. }) => {}
            Err(Refused::Error { message }) => return Err(message),
            Err(refused) => return Err(format!("{refused:?}")),
        }
    }
    Ok(())
}

fn changed(folder: &Path, id: &str) -> DateTime<Utc> {
    let time = std::fs::metadata(folder.join(format!("{id}.md"))).and_then(|m| m.modified());
    time.map_or(DateTime::<Utc>::MIN_UTC, DateTime::from)
}
