//! The files collectors write (contract version 1) and how strictly they are read.

use chrono::{DateTime, NaiveDate, Utc};
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const VERSION: u64 = 1;
/// The largest contract file is a summary of 200,000 characters with 500 targets, well below this.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;

pub type Counts = BTreeMap<String, u64>;

/// Where a file lies: `evidence/<category>/<name>.json` or `status/<category>[/<name>].json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub evidence: bool,
    pub category: String,
    /// The date of evidence, the host of a status (empty without one).
    pub name: String,
}

impl Place {
    /// `evidence/trivy`, `status/hosts`: also the key of the category's expected interval.
    pub fn key(&self) -> String {
        format!("{}/{}", if self.evidence { "evidence" } else { "status" }, self.category)
    }

    pub fn file(&self) -> String {
        let name = if self.name.is_empty() { String::new() } else { format!("/{}", self.name) };
        format!("{}{name}.json", self.key())
    }
}

#[derive(Debug, Clone)]
pub enum Content {
    Evidence(Evidence),
    Status(Status),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Evidence {
    pub category: String,
    pub date: NaiveDate,
    #[serde(deserialize_with = "timestamp")]
    pub received_at: DateTime<Utc>,
    pub counts: Counts,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Target {
    pub name: String,
    pub counts: Counts,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub host: String,
    pub received_at: DateTime<Utc>,
    pub facts: Facts,
}

#[derive(Debug, Clone)]
pub enum Facts {
    Hosts(Vec<System>),
    WireGuard(Vec<Peer>),
    Mamori(Mamori),
    Alerts(Wazuh),
    Agents(Vec<Agent>),
    Monitors(Vec<Monitor>),
    Dns(Dns),
    Tools(Vec<Tool>),
    Calendar(Vec<Deadline>),
    Ciso(Register),
    Advisories(Vec<Advisory>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct System {
    pub name: String,
    pub status: String,
    pub cpu: Option<f64>,
    pub memory: Option<f64>,
    pub disk: Option<f64>,
    pub uptime_seconds: Option<u64>,
    pub last_seen: Option<String>,
    pub agent_version: Option<String>,
    pub cores: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub name: String,
    pub endpoint: Option<String>,
    pub allowed_ips: String,
    pub latest_handshake: Option<String>,
    pub received_bytes: u64,
    pub sent_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mamori {
    #[serde(skip_deserializing)]
    pub host: String,
    pub pending_updates: u64,
    pub security_updates: u64,
    pub reboot_required: bool,
    pub last_boot: Option<String>,
    pub ufw: String,
    pub fail2ban: String,
    pub crowdsec: String,
    pub mamori_version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Wazuh {
    pub since: String,
    pub total: u64,
    #[serde(default)]
    pub events: u64,
    pub by_agent: Counts,
    pub rules: Vec<Rule>,
    pub alerts: Vec<Alert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub description: String,
    pub level: u64,
    pub count: u64,
    #[serde(default)]
    pub agents: Counts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alert {
    #[serde(deserialize_with = "timestamp")]
    pub at: DateTime<Utc>,
    pub level: u64,
    pub rule: String,
    pub description: String,
    pub agent: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub name: String,
    pub status: String,
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Monitor {
    pub name: String,
    pub domain: Option<String>,
    pub status: String,
    pub day_percent: f64,
    pub month_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dns {
    #[serde(skip_deserializing)]
    pub host: String,
    pub queries: u64,
    pub blocked: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub url: String,
    pub up: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deadline {
    pub name: String,
    pub kind: String,
    #[serde(default, deserialize_with = "day")]
    pub date: Option<NaiveDate>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Advisory {
    pub title: String,
    pub url: String,
    pub published: String,
    #[serde(default)]
    pub summary: String,
}

/// The ISMS register, read from CISO Assistant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Register {
    #[serde(default)]
    pub url: String,
    pub assessments: Vec<Assessment>,
    pub requirements: Vec<Requirement>,
    pub risks: Vec<Risk>,
    pub controls: Vec<Control>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Assessment {
    pub name: String,
    pub framework: String,
    pub total: u64,
    pub by_result: Counts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requirement {
    pub assessment: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub name: String,
    pub result: String,
    #[serde(default)]
    pub note: String,
    /// Neither met nor out of scope.
    #[serde(skip_deserializing)]
    pub open: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Risk {
    pub name: String,
    pub current: Option<String>,
    pub residual: Option<String>,
    pub treatment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Control {
    pub name: String,
    pub status: String,
    #[serde(default, deserialize_with = "day")]
    pub due: Option<NaiveDate>,
    #[serde(skip_deserializing)]
    pub overdue: bool,
}

/// The status categories Yagura knows; others are ignored.
pub const STATUS: [&str; 11] = [
    "hosts",
    "wireguard",
    "mamori-status",
    "wazuh-alerts",
    "wazuh-agents",
    "uptime-monitors",
    "dns",
    "tools",
    "calendar",
    "ciso",
    "advisories",
];

/// `[a-z][a-z0-9_-]{0,31}`
pub fn is_name(text: &str) -> bool {
    text.len() <= 32 && text.starts_with(|c: char| c.is_ascii_lowercase()) && text.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

/// ISO 8601 with an offset, also Wazuh's `+0000` without the colon.
fn timestamp<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
    let text = String::deserialize(d)?;
    DateTime::parse_from_rfc3339(&text)
        .or_else(|_| DateTime::parse_from_str(&text, "%Y-%m-%dT%H:%M:%S%.f%z"))
        .map(|t| t.to_utc())
        .map_err(|_| D::Error::custom("not an ISO 8601 time"))
}

/// A day, also given as a full timestamp.
fn day<'de, D: Deserializer<'de>>(d: D) -> Result<Option<NaiveDate>, D::Error> {
    let Some(text) = Option::<String>::deserialize(d)? else { return Ok(None) };
    let day = text.get(..10).and_then(|t| t.parse().ok());
    day.map(Some).ok_or_else(|| D::Error::custom("not an ISO 8601 date"))
}

/// Reads one file. The error says what is wrong with it.
pub fn parse(place: &Place, bytes: &[u8]) -> Result<Content, String> {
    let value: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    match value["v"].as_u64() {
        Some(VERSION) => {}
        Some(v) => return Err(format!("format version {v} is not supported (Yagura reads version {VERSION})")),
        None => return Err("no format version".into()),
    }
    if value["category"] != place.category.as_str() {
        return Err("belongs to another category".into());
    }
    if place.evidence {
        let evidence: Evidence = typed(value)?;
        if evidence.date.to_string() != place.name {
            return Err("belongs to another date".into());
        }
        return Ok(Content::Evidence(evidence));
    }
    let raw: RawStatus = typed(value)?;
    let host = raw.host.unwrap_or_default();
    // A file without a host in its name may still say which host wrote it.
    if !place.name.is_empty() && host != place.name {
        return Err("belongs to another host".into());
    }
    let facts = facts(&place.category, &host, raw.facts)?;
    Ok(Content::Status(Status {
        host,
        received_at: raw.received_at,
        facts,
    }))
}

#[derive(Deserialize)]
struct RawStatus {
    host: Option<String>,
    #[serde(deserialize_with = "timestamp")]
    received_at: DateTime<Utc>,
    facts: Value,
}

fn facts(category: &str, host: &str, mut facts: Value) -> Result<Facts, String> {
    Ok(match category {
        "hosts" => Facts::Hosts(list(&mut facts, "systems")?),
        "wireguard" => Facts::WireGuard(list(&mut facts, "peers")?),
        "mamori-status" if host.is_empty() => return Err("doesn't say its host".into()),
        "mamori-status" => Facts::Mamori(Mamori {
            host: host.into(),
            ..typed(facts)?
        }),
        "wazuh-alerts" => Facts::Alerts(typed(facts)?),
        "wazuh-agents" => Facts::Agents(list(&mut facts, "agents")?),
        "uptime-monitors" => Facts::Monitors(list(&mut facts, "monitors")?),
        "dns" => Facts::Dns(Dns {
            host: host.into(),
            ..typed(facts)?
        }),
        "tools" => Facts::Tools(list(&mut facts, "tools")?),
        "calendar" => Facts::Calendar(list(&mut facts, "deadlines")?),
        "ciso" => Facts::Ciso(typed(facts)?),
        "advisories" => Facts::Advisories(list(&mut facts, "advisories")?),
        other => return Err(format!("unknown category {other}")),
    })
}

fn list<T: DeserializeOwned>(facts: &mut Value, field: &str) -> Result<Vec<T>, String> {
    let rows = facts.get_mut(field).ok_or_else(|| format!("facts without {field}"))?;
    typed(rows.take())
}

fn typed<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    // Serde's message may quote the file, so it is cut.
    serde_json::from_value(value).map_err(|e| e.to_string().chars().take(200).collect())
}
