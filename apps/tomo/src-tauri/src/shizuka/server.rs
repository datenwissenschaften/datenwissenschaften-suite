//! The status API on `127.0.0.1:47131`, as the Python Shizuka served it: `GET /status` for anyone
//! on this machine, `GET /cmd?do=...&value=...` only with the `X-Shizuka: 1` header. Web pages can't
//! send that header to localhost without a CORS preflight, which is refused, so a website can't
//! change the fan profile.

use crate::state::Tomo;
use crate::{log, tray};
use std::sync::Arc;
use suite_i18n::tr;
use tauri::{AppHandle, Manager};
use tiny_http::{Header, Method, Request, Response, Server};

const ADDRESS: &str = "127.0.0.1:47131";
const COMMANDS: [&str; 9] = ["show", "ask", "too_loud", "more_power", "right", "mode", "cycle", "output", "quit"];

pub fn start(handle: AppHandle) -> Option<Arc<Server>> {
    let server = match Server::http(ADDRESS) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            log::line(&format!("status API not started: {e}"));
            tray::notify(&handle, "Shizuka", &tr!("Port 47131 is taken: is the old Shizuka still running?"));
            return None;
        }
    };
    let s = server.clone();
    std::thread::spawn(move || s.incoming_requests().for_each(|req| respond(&handle, req)));
    Some(server)
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).expect("static header")
}

fn json(code: u16, body: &serde_json::Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body.to_string())
        .with_status_code(code)
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Access-Control-Allow-Origin", "*"))
        .with_header(header("Cache-Control", "no-store"))
}

fn query<'a>(q: &'a str, key: &str) -> Option<&'a str> {
    q.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn respond(handle: &AppHandle, req: Request) {
    let url = req.url().to_string();
    let (path, q) = url.split_once('?').unwrap_or((&url, ""));
    let allowed = req.headers().iter().any(|h| h.field.equiv("X-Shizuka") && h.value.as_str() == "1");
    let shizuka = &handle.state::<Tomo>().shizuka;
    let response = match (req.method(), path) {
        (Method::Options, _) => {
            let r = Response::empty(204).with_header(header("Access-Control-Allow-Origin", "*"));
            let r = r
                .with_header(header("Access-Control-Allow-Methods", "GET"))
                .with_header(header("Access-Control-Allow-Private-Network", "true"));
            let _ = req.respond(r);
            return;
        }
        (Method::Get, "/status") => json(200, &shizuka.status()),
        (Method::Get, "/cmd") if !allowed => json(403, &serde_json::json!({"error": "missing header"})),
        (Method::Get, "/cmd") => match query(q, "do").filter(|n| COMMANDS.contains(n)) {
            Some(name) => match shizuka.dispatch(handle, name, query(q, "value")) {
                Ok(()) => json(200, &serde_json::json!({"ok": true})),
                Err(e) => json(400, &serde_json::json!({"error": e})),
            },
            None => json(400, &serde_json::json!({"error": "unknown command"})),
        },
        _ => json(404, &serde_json::json!({"error": "not found"})),
    };
    let _ = req.respond(response);
}
