//! The Anthropic Messages API over raw HTTP (Rust has no official SDK): one JSON call for the planner
//! and the ranker, one streamed call for answers. The key goes only into the `x-api-key` header and
//! never into an error message or a log line.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::time::Duration;
use suite_i18n::tr;

pub const API: &str = "https://api.anthropic.com";
const VERSION: &str = "2026-10-21";
/// Fast and cheap: query planning and ranking.
pub const FAST_MODEL: &str = "claude-haiku-5-5";
/// Answers from the documents.
pub const ANSWER_MODEL: &str = "claude-opus-5-5";
/// A refused answer is re-run server-side on the model Anthropic recommends for the refusal category.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

pub struct Claude {
    base: String,
    key: String,
    http: reqwest::blocking::Client,
}

impl Claude {
    /// `base` is the API's origin; tests point it at a local mock.
    pub fn new(base: &str, key: String) -> Claude {
        Claude {
            base: base.trim_end_matches('/').to_string(),
            key,
            http: http(Some(Duration::from_secs(180))),
        }
    }

    fn post(&self, body: &Value, beta: Option<&str>) -> Result<reqwest::blocking::Response, String> {
        let mut req = self
            .http
            .post(format!("{}/v1/messages", self.base))
            .header("x-api-key", &self.key)
            .header("anthropic-version", VERSION)
            .json(body);
        if let Some(beta) = beta {
            req = req.header("anthropic-beta", beta);
        }
        let res = req.send().map_err(|e| {
            if e.is_timeout() {
                tr!("Claude did not answer in time")
            } else {
                tr!("No connection to Claude")
            }
        })?;
        match res.status().as_u16() {
            200 => Ok(res),
            401 | 403 => Err(tr!("Claude refused the API key (Tomo → Saga → API key)")),
            429 => Err(tr!("Claude is busy (rate limit), try again in a minute")),
            s if s >= 500 => Err(tr!("Claude is unavailable right now")),
            s => Err(tr!("Claude rejected the request ({status}): {error}", status = s, error = error_message(res))),
        }
    }

    /// One structured-output call: the reply is JSON matching `schema`. Thinking is off and effort
    /// low, since planning and ranking are quick classification work.
    pub fn json(&self, system: &str, user: &str, schema: Value, max_tokens: u32) -> Result<Value, String> {
        let body = json!({
            "model": FAST_MODEL,
            "max_tokens": max_tokens,
            "thinking": {"type": "disabled"},
            "output_config": {"effort": "low", "format": {"type": "json_schema", "schema": schema}},
            "system": system,
            "messages": [{"role": "user", "content": user}],
        });
        let reply: Value = self.post(&body, None)?.json().map_err(|_| tr!("Claude sent an unreadable reply"))?;
        match reply["stop_reason"].as_str() {
            Some("refusal") => return Err(tr!("Claude declined this request")),
            Some("max_tokens") => return Err(tr!("Claude's reply was cut off")),
            _ => {}
        }
        let text = reply["content"]
            .as_array()
            .and_then(|blocks| blocks.iter().find(|b| b["type"] == "text"))
            .and_then(|b| b["text"].as_str())
            .ok_or_else(|| tr!("Claude sent no text"))?;
        serde_json::from_str(text).map_err(|_| tr!("Claude's reply was not the expected JSON"))
    }

    /// Streams an answer (server-sent events) and hands each piece of text to `on_text`.
    pub fn stream(&self, system: &str, messages: Value, on_text: &mut dyn FnMut(&str)) -> Result<(), String> {
        let body = json!({
            "model": ANSWER_MODEL,
            "max_tokens": 16000,
            "stream": true,
            "output_config": {"effort": "medium"},
            "fallbacks": "default",
            "system": system,
            "messages": messages,
        });
        let res = self.post(&body, Some(FALLBACK_BETA))?;
        let mut stop = None;
        for line in BufReader::new(res).lines() {
            let line = line.map_err(|_| tr!("The connection to Claude broke off"))?;
            let Some(data) = line.strip_prefix("data:") else { continue };
            let Ok(event) = serde_json::from_str::<Value>(data.trim()) else { continue };
            match event["type"].as_str() {
                Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
                    on_text(event["delta"]["text"].as_str().unwrap_or_default());
                }
                Some("message_delta") => stop = event["delta"]["stop_reason"].as_str().map(str::to_string),
                Some("error") => return Err(tr!("Claude stopped: {error}", error = event["error"]["message"].as_str().unwrap_or("error"))),
                _ => {}
            }
        }
        match stop.as_deref() {
            Some("refusal") => Err(tr!("Claude declined to answer this question")),
            Some("max_tokens") => Err(tr!("Claude's answer was cut off")),
            Some(_) => Ok(()),
            None => Err(tr!("The connection to Claude broke off")),
        }
    }
}

/// An HTTP client for Saga (Claude, the model download). reqwest is built without a TLS provider, like
/// the updater's, which installs the same ring provider (deprecated only for lacking post-quantum key
/// exchange). Without one, the client's first TLS use panics inside reqwest's thread and hangs the caller.
pub fn http(timeout: Option<Duration>) -> reqwest::blocking::Client {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut builder = reqwest::blocking::Client::builder().connect_timeout(Duration::from_secs(15));
    if let Some(t) = timeout {
        builder = builder.timeout(t);
    }
    builder.build().expect("an HTTP client with default settings builds")
}

fn error_message(res: reqwest::blocking::Response) -> String {
    res.json::<Value>()
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_default()
}
