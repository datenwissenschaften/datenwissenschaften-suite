//! Equal alerts become one group per rule and agent; "Seen" hides a group until a newer alert arrives.

use crate::contract::Alert;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What was marked seen, kept in the app's own config folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    /// Rule and agent to the newest alert seen.
    alerts: BTreeMap<String, DateTime<Utc>>,
    advisories: BTreeSet<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub rule: String,
    pub agent: String,
    /// Of the newest alert.
    pub description: String,
    /// The highest in the group.
    pub level: u64,
    pub first: DateTime<Utc>,
    pub newest: DateTime<Utc>,
    /// Alerts newer than the last "Seen".
    pub new: usize,
    /// Newest first.
    pub alerts: Vec<Alert>,
}

/// A group as the window showed it, up to its newest alert there.
#[derive(Debug, Clone, Deserialize)]
pub struct Shown {
    pub rule: String,
    pub agent: String,
    pub until: DateTime<Utc>,
}

/// One line of the local attention log: how long an alert waited for "Seen" (experiment yagura-attention).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reaction {
    pub rule: String,
    pub agent: String,
    pub alert_at: DateTime<Utc>,
    pub seen_at: DateTime<Utc>,
    pub hours: f64,
}

pub fn group<'a>(alerts: impl Iterator<Item = &'a Alert>, seen: &Seen) -> Vec<Group> {
    let mut groups: BTreeMap<(&str, &str), Vec<&Alert>> = BTreeMap::new();
    for alert in alerts {
        groups.entry((&alert.rule, &alert.agent)).or_default().push(alert);
    }
    let mut groups: Vec<Group> = groups
        .into_iter()
        .map(|((rule, agent), mut alerts)| {
            alerts.sort_by_key(|a| std::cmp::Reverse(a.at));
            let until = seen.alerts.get(&key(rule, agent));
            Group {
                rule: rule.into(),
                agent: agent.into(),
                description: alerts[0].description.clone(),
                level: alerts.iter().map(|a| a.level).max().unwrap_or_default(),
                first: alerts[alerts.len() - 1].at,
                newest: alerts[0].at,
                new: alerts.iter().filter(|a| until.is_none_or(|seen| a.at > *seen)).count(),
                alerts: alerts.into_iter().cloned().collect(),
            }
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.newest));
    groups
}

/// Rule and agent as one unambiguous text.
fn key(rule: &str, agent: &str) -> String {
    serde_json::json!([rule, agent]).to_string()
}

impl Seen {
    /// Marks a group seen up to `until`, the newest alert that was on screen. `None` when nothing in it was new.
    pub fn mark(&mut self, group: &Group, until: DateTime<Utc>, now: DateTime<Utc>) -> Option<Reaction> {
        // Never beyond now: an alert dated in the future must not hide the ones that come later.
        let until = until.min(now);
        let before = self.alerts.get(&key(&group.rule, &group.agent)).copied();
        let waiting = group
            .alerts
            .iter()
            .map(|a| a.at)
            .filter(|at| *at <= until && before.is_none_or(|seen| *at > seen));
        let alert_at = waiting.min()?;
        // Alerts stay in the evidence for 7 days.
        self.alerts.retain(|_, seen| now - *seen < Duration::days(30));
        self.alerts.insert(key(&group.rule, &group.agent), until);
        Some(Reaction {
            rule: group.rule.clone(),
            agent: group.agent.clone(),
            alert_at,
            seen_at: now,
            hours: (now - alert_at).num_seconds() as f64 / 3600.0,
        })
    }

    /// Marks the groups on screen seen, each up to what it showed there. One that left the evidence is skipped.
    pub fn mark_all(&mut self, groups: &[Group], shown: &[Shown], now: DateTime<Utc>) -> Vec<Reaction> {
        let marked = shown.iter().filter_map(|s| {
            let group = groups.iter().find(|g| g.rule == s.rule && g.agent == s.agent)?;
            self.mark(group, s.until, now)
        });
        marked.collect()
    }

    pub fn knows_advisory(&self, key: &str) -> bool {
        self.advisories.contains(key)
    }

    /// The advisories on screen are no longer new; ones that left the list are forgotten.
    pub fn mark_advisories(&mut self, keys: impl IntoIterator<Item = String>) {
        self.advisories = keys.into_iter().collect();
    }
}
