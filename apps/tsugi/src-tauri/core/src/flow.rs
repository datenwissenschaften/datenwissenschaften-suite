//! What Flow Launcher asks: it starts Tsugi with a JSON request for every key press (`query`) and again on Enter
//! (`add`). Only `add` writes, and it needs neither the running app nor a connection.

use crate::board::{self, Refused};
use crate::draft;
use crate::settings::Settings;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use suite_i18n::tr;

#[derive(Deserialize)]
struct Request {
    method: String,
    #[serde(default)]
    parameters: Vec<Value>,
}

/// The answer to one request, always JSON.
pub fn answer(request: &str, settings: &Result<Settings, String>, today: NaiveDate) -> Value {
    let Ok(request) = serde_json::from_str::<Request>(request) else {
        return offer(&tr!("Tsugi doesn't understand this request"), "", None);
    };
    let words = request.parameters.first().and_then(Value::as_str).unwrap_or_default().trim();
    match request.method.as_str() {
        "query" => query(words, settings),
        "add" if !words.is_empty() => add(words, settings, today).map_or_else(|e| message(&e), |()| json!({})),
        _ => json!({ "result": [] }),
    }
}

fn query(words: &str, settings: &Result<Settings, String>) -> Value {
    match settings {
        Err(e) => offer(e, "", None),
        Ok(s) if s.folder.is_none() => offer(&tr!("Choose a folder in Tsugi first"), "", None),
        Ok(_) if words.is_empty() => offer(&tr!("New todo"), &tr!("Type what is to be done"), None),
        Ok(_) => offer(words, &tr!("Enter saves it, Claude words it"), Some(words)),
    }
}

fn add(words: &str, settings: &Result<Settings, String>, today: NaiveDate) -> Result<(), String> {
    let folder = settings.as_ref().map_err(String::clone)?.folder.as_ref();
    let folder = folder.ok_or_else(|| tr!("Choose a folder in Tsugi first"))?;
    board::add(folder, draft::note(words, today), today)
        .map(|_| ())
        .map_err(|refused| match refused {
            Refused::Error { message } => message,
            other => format!("{other:?}"),
        })
}

fn offer(title: &str, subtitle: &str, add: Option<&str>) -> Value {
    let mut result = json!({ "Title": title, "SubTitle": subtitle, "IcoPath": "icon.png" });
    if let Some(words) = add {
        result["JsonRPCAction"] = json!({ "method": "add", "parameters": [words] });
    }
    json!({ "result": [result] })
}

/// Shown by Flow Launcher after Enter, when saving failed.
fn message(error: &str) -> Value {
    json!({ "method": "Flow.Launcher.ShowMsg", "parameters": [tr!("The todo was not saved"), error, ""] })
}

/// Flow Launcher's description of the plugin; `exe` is the installed Tsugi, so an update of Tsugi updates this too.
pub fn plugin(exe: &str, version: &str) -> Value {
    json!({
        "ID": "6E0F5B0C4C0B4F0E9B7C7B1D2A5E93D4",
        "ActionKeyword": "td",
        "Name": "Tsugi",
        "Description": tr!("Adds a todo to Tsugi"),
        "Author": "Datenwissenschaften",
        "Version": version,
        "Language": "executable",
        "Website": "https://github.com/datenwissenschaften/datenwissenschaften-suite",
        "IcoPath": "icon.png",
        "ExecuteFileName": exe,
    })
}
