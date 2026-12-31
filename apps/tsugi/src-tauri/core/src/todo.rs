//! One todo: a Markdown file whose front matter holds one-line `key: value` pairs, a small part of YAML that people,
//! Claude and Tsugi can all write. Values are always text; keys Tsugi doesn't know are kept.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use suite_i18n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Column {
    Inbox,
    Ready,
    Today,
    Doing,
    Waiting,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    Me,
    Claude,
    Together,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Company,
    Private,
    Server,
}

/// How much work it is, and so how much experience it gives. Without one it counts as medium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    pub fn xp(self) -> u32 {
        match self {
            Size::Small => 10,
            Size::Medium => 30,
            Size::Large => 80,
        }
    }
}

/// The key with the experience a done todo gave.
const XP: &str = "xp";

/// Work that deletes, publishes, pays, sends or changes a server: Claude prepares it and waits for `Given`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Approval {
    Needed,
    Given,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub title: String,
    pub column: Column,
    pub who: Who,
    pub area: Area,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Size>,
    /// Where it came from, such as `note`, `draft`, `mail` or `server`.
    pub source: String,
    pub created: NaiveDate,
    /// Real deadlines only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<NaiveDate>,
    /// Waiting until this day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<NaiveDate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<Approval>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<NaiveDate>,
    /// `yes`: turned down instead of finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected: Option<String>,
    /// The Markdown below the front matter.
    #[serde(default)]
    pub notes: String,
    #[serde(flatten)]
    pub other: BTreeMap<String, String>,
}

/// The order in the file; other keys follow.
const ORDER: [&str; 13] = [
    "title",
    "column",
    "who",
    "area",
    "size",
    "due",
    "from",
    "waiting_for",
    "approval",
    "source",
    "created",
    "done",
    "rejected",
];

impl Todo {
    pub fn parse(text: &str) -> Result<Todo, String> {
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let (head, notes) = text
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n").or_else(|| rest.strip_suffix("\n---").map(|head| (head, ""))))
            .ok_or_else(|| tr!("the front matter between two --- lines is missing"))?;
        let mut fields = Map::new();
        for line in head.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let (key, value) = pair(line).ok_or_else(|| tr!("this line is not \"key: value\": {line}", line = line))?;
            if fields.contains_key(key) {
                return Err(tr!("{key} is there twice", key = key));
            }
            // An empty value is a missing one.
            if !value.is_empty() {
                fields.insert(key.into(), value.into());
            }
        }
        fields.insert("notes".into(), notes.trim().into());
        serde_json::from_value(Value::Object(fields)).map_err(|e| e.to_string())
    }

    pub fn text(&self) -> String {
        let Ok(Value::Object(mut fields)) = serde_json::to_value(self) else {
            unreachable!("a todo is an object")
        };
        fields.remove("notes");
        let mut head = String::new();
        let mut add = |key: &str, value: Value| {
            if let Some(value) = value.as_str().filter(|v| !v.trim().is_empty()) {
                head += &format!("{key}: {}\n", quoted(value.trim()));
            }
        };
        for key in ORDER {
            add(key, fields.remove(key).unwrap_or_default());
        }
        for (key, value) in fields {
            add(&key, value);
        }
        let notes = self.notes.trim();
        let gap = if notes.is_empty() { "" } else { "\n" };
        format!("---\n{head}---\n{gap}{notes}{gap}")
    }

    /// What follows from the column and the day. Settling twice changes nothing more.
    pub fn settle(&mut self, today: NaiveDate) {
        if self.column == Column::Waiting && self.from.is_some_and(|day| day <= today) {
            self.column = Column::Ready;
        }
        if self.column != Column::Waiting {
            self.from = None;
        }
        if self.column == Column::Done {
            if self.done.is_none() {
                self.done = Some(today);
                if self.rejected.is_none() {
                    self.other.insert(XP.into(), self.size.unwrap_or(Size::Medium).xp().to_string());
                }
            }
        } else {
            self.done = None;
            self.rejected = None;
            self.other.remove(XP);
        }
    }

    /// The experience it gave. A file can't claim more than a large one gives.
    pub fn xp(&self) -> u32 {
        let given = self.other.get(XP).and_then(|xp| xp.parse().ok()).unwrap_or(0);
        Size::Large.xp().min(given)
    }

    /// Whether it takes one of the person's places in Today, also once it is in progress. Claude's own work doesn't.
    pub fn takes_a_place(&self) -> bool {
        matches!(self.column, Column::Today | Column::Doing) && self.who != Who::Claude
    }
}

/// `key: value`, with the value's quotes taken off. `None` for anything nested, listed or over several lines.
fn pair(line: &str) -> Option<(&str, String)> {
    let (key, value) = line.split_once(':')?;
    let value = value.strip_prefix(' ').or(value.is_empty().then_some(value))?.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || matches!(value, "|" | ">" | "|-" | ">-") {
        return None;
    }
    let value = if value.starts_with('"') {
        serde_json::from_str(value).ok()?
    } else if let Some(inner) = value.strip_prefix('\'') {
        inner.strip_suffix('\'')?.replace("''", "'")
    } else {
        value.into()
    };
    Some((key, value))
}

/// Quoted where YAML would read the plain text as something else. A JSON string is a YAML string too.
fn quoted(value: &str) -> String {
    let special = value.starts_with(|c: char| "!&*-?|>@`\"'%#{}[],:=~".contains(c));
    if special || value.contains(": ") || value.contains(" #") || value.ends_with(':') || value.contains(char::is_control) {
        Value::from(value).to_string()
    } else {
        value.into()
    }
}
