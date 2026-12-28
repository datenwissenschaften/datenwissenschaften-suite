//! Role 1: Claude turns a question in plain language into a query for the local index, and expands it
//! with synonyms, German and English variants, likely senders and document types in the same call.

use super::{Claude, Query, Turn};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use suite_i18n::tr;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    /// Words from the question that should appear in the pages.
    pub keywords: Vec<String>,
    /// Synonyms and German/English variants ("car insurance": "Kfz-Versicherung", "Autoversicherung").
    pub synonyms: Vec<String>,
    pub senders: Vec<String>,
    /// Kinds of document ("invoice", "Rechnung", "policy").
    pub doc_types: Vec<String>,
    /// `YYYY-MM-DD`, empty for none.
    pub date_from: String,
    pub date_to: String,
    /// Parts of folder or file names, such as "Insurance".
    pub folders: Vec<String>,
    /// "answer" when the question asks for a fact the documents can tell, "find" otherwise.
    pub intent: String,
}

const SYSTEM: &str = "You turn a person's question about their own PDF archive (invoices, insurance, \
contracts, letters, tax papers; English, German or Estonian) into a full-text search. \
keywords: 2 to 6 distinctive words from the question that will literally appear in the wanted pages. \
synonyms: up to 10 other words for the same things, in German and English, including German compounds \
(car insurance: Kfz-Versicherung, Autoversicherung, Kfz-Haftpflicht) and the official terms the papers \
themselves use (Abmeldung of a vehicle: Außerbetriebsetzung, Stilllegung; Estonian company confirmation: \
registry card, registrikaart, business register). \
senders: up to 5 companies or people likely to have sent such a document, else []. \
doc_types: up to 5 names of the kind of document in German and English (invoice, Rechnung, policy, Police), else []. \
date_from/date_to: an ISO date range when the question implies one (resolve 'last year' against today), else \"\". \
folders: folder or file name parts only if the question names one, else []. \
intent: \"answer\" if the question asks for a fact (an amount, a date, a number), \"find\" if it looks for a document. \
A follow-up question refers to the earlier questions.";

fn schema() -> serde_json::Value {
    let list = json!({"type": "array", "items": {"type": "string"}});
    json!({
        "type": "object",
        "properties": {
            "keywords": list, "synonyms": list, "senders": list, "doc_types": list,
            "date_from": {"type": "string"},
            "date_to": {"type": "string"},
            "folders": list,
            "intent": {"type": "string", "enum": ["find", "answer"]}
        },
        "required": ["keywords", "synonyms", "senders", "doc_types", "date_from", "date_to", "folders", "intent"],
        "additionalProperties": false
    })
}

/// Plans already made, by today's date, earlier questions and question: asking again costs nothing.
#[derive(Default)]
pub struct PlanCache(Mutex<HashMap<String, Plan>>);

/// Enough for a day of questions; the cache starts over when full.
const CACHED: usize = 500;

pub fn plan(claude: &Claude, cache: &PlanCache, question: &str, history: &[Turn], today: &str) -> Result<Plan, String> {
    let earlier: Vec<&str> = history.iter().rev().take(4).rev().map(|t| t.question.as_str()).collect();
    let user = format!(
        "Today is {today}.\nEarlier questions: {}\nQuestion: {question}",
        if earlier.is_empty() { "none".into() } else { earlier.join(" | ") }
    );
    let key = user.to_lowercase();
    if let Some(plan) = cache.0.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Ok(plan.clone());
    }
    let value = claude.json(SYSTEM, &user, schema(), 2048)?;
    let plan: Plan = serde_json::from_value(value).map_err(|_| tr!("Claude's search plan was incomplete"))?;
    let mut cached = cache.0.lock().unwrap_or_else(|e| e.into_inner());
    if cached.len() >= CACHED {
        cached.clear();
    }
    cached.insert(key, plan.clone());
    Ok(plan)
}

/// Words a plain search skips (English and German).
const STOP: &[&str] = &[
    "the", "and", "for", "from", "with", "what", "when", "where", "which", "how", "much", "did", "does", "was", "were", "are", "have", "has", "had", "this",
    "that", "last", "year", "my", "der", "die", "das", "und", "von", "mit", "wie", "viel", "habe", "ich", "für", "wann", "welche", "letztes", "jahr",
];

impl Plan {
    /// Without Claude: the question's own words.
    pub fn local(question: &str) -> Plan {
        let keywords = question
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 3 && !STOP.contains(&w.to_lowercase().as_str()))
            .map(str::to_string)
            .collect();
        Plan {
            keywords,
            intent: "find".into(),
            ..Plan::default()
        }
    }

    /// The question's own words.
    pub fn query(&self) -> Query {
        self.with(self.keywords.clone())
    }

    /// Claude's expansion: synonyms, translations, senders and document types.
    pub fn expanded(&self) -> Query {
        self.with([&self.synonyms, &self.senders, &self.doc_types].into_iter().flatten().cloned().collect())
    }

    fn with(&self, keywords: Vec<String>) -> Query {
        Query {
            keywords,
            date_from: self.date_from.clone(),
            date_to: self.date_to.clone(),
            folders: self.folders.clone(),
        }
    }
}
