//! A local stand-in for the Anthropic Messages API: answers the planner, the ranker and streamed
//! answers from a script, and records every request.

use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Response, Server};

#[derive(Debug, Default, Clone)]
pub struct Script {
    pub plan: Option<String>,
    pub reason: Option<String>,
    /// The ranker keeps only the hit with this file name; all of them while unset.
    pub relevant: Option<String>,
    pub answer: Option<String>,
    pub fail: Option<u16>,
    pub refuse: bool,
}

#[derive(Debug, Clone)]
pub struct Recorded {
    pub headers: Vec<(String, String)>,
    pub body: Value,
    pub raw: String,
}

pub struct Mock {
    pub url: String,
    pub script: Arc<Mutex<Script>>,
    pub requests: Arc<Mutex<Vec<Recorded>>>,
    server: Arc<Server>,
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.server.unblock();
    }
}

fn message(text: &str) -> String {
    json!({
        "id": "msg_mock", "type": "message", "role": "assistant", "model": "mock",
        "content": [{"type": "text", "text": text}], "stop_reason": "end_turn",
        "usage": {"input_tokens": 1, "output_tokens": 1}
    })
    .to_string()
}

fn sse(script: &Script) -> String {
    let event = |name: &str, data: Value| format!("event: {name}\ndata: {data}\n\n");
    let mut out = event(
        "message_start",
        json!({"type": "message_start", "message": {"id": "msg_mock", "type": "message"}}),
    );
    out += &event(
        "content_block_start",
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
    );
    if !script.refuse {
        for word in script.answer.clone().unwrap_or_default().split_inclusive(' ') {
            out += &event(
                "content_block_delta",
                json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": word}}),
            );
        }
    }
    out += &event("content_block_stop", json!({"type": "content_block_stop", "index": 0}));
    let stop = if script.refuse { "refusal" } else { "end_turn" };
    out += &event(
        "message_delta",
        json!({"type": "message_delta", "delta": {"stop_reason": stop}, "usage": {"output_tokens": 5}}),
    );
    out + &event("message_stop", json!({"type": "message_stop"}))
}

/// The ranker's reply: every hit id it was shown, in order, with the scripted reason.
fn ranking(body: &Value, reason: &str, relevant: &str) -> String {
    let user: String = body["messages"][0]["content"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains(relevant))
        .collect::<Vec<_>>()
        .join("\n");
    let results: Vec<Value> = user
        .lines()
        .filter_map(|l| l.strip_prefix("id ")?.split(':').next()?.parse::<usize>().ok())
        .map(|id| json!({"id": id, "reason": reason}))
        .collect();
    message(&json!({ "results": results }).to_string())
}

impl Mock {
    pub fn start() -> Mock {
        let server = Arc::new(Server::http("127.0.0.1:0").expect("mock server starts"));
        let url = format!("http://{}", server.server_addr().to_ip().expect("an IP address"));
        let script = Arc::new(Mutex::new(Script::default()));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (s, sc, rq) = (server.clone(), script.clone(), requests.clone());
        std::thread::spawn(move || {
            for mut req in s.incoming_requests() {
                let mut raw = String::new();
                let _ = req.as_reader().read_to_string(&mut raw);
                let body: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
                let headers = req
                    .headers()
                    .iter()
                    .map(|h| (h.field.to_string().to_lowercase(), h.value.to_string()))
                    .collect();
                rq.lock().unwrap().push(Recorded {
                    headers,
                    body: body.clone(),
                    raw,
                });
                let script = sc.lock().unwrap().clone();
                let schema = &body["output_config"]["format"]["schema"]["properties"];
                let (status, text, kind) = if let Some(code) = script.fail {
                    (
                        code,
                        json!({"type": "error", "error": {"type": "api_error", "message": "mock failure"}}).to_string(),
                        "application/json",
                    )
                } else if body["stream"] == true {
                    (200, sse(&script), "text/event-stream")
                } else if schema.get("keywords").is_some() {
                    match &script.plan {
                        Some(plan) => (200, message(plan), "application/json"),
                        None => (500, "{}".into(), "application/json"),
                    }
                } else {
                    (
                        200,
                        ranking(&body, script.reason.as_deref().unwrap_or(""), script.relevant.as_deref().unwrap_or("")),
                        "application/json",
                    )
                };
                let header = Header::from_bytes("Content-Type", kind).expect("a header");
                let _ = req.respond(Response::from_string(text).with_status_code(status).with_header(header));
            }
        });
        Mock { url, script, requests, server }
    }
}
