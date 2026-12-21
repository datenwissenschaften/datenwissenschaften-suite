//! Shizuka (fans and power) as a section of Tomo: a loop thread that idles while the section is off.

pub mod ask;
mod audio;
mod bridge;
mod engine;
mod gpu;
mod power;
mod run;
mod sensors;
mod server;
mod store;

use crate::popup;
use crate::state::lock;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use tauri::AppHandle;
use tomo_core::shizuka::audio::OutputKind;
use tomo_core::shizuka::control::{Command, Question, Telemetry};
use tomo_core::shizuka::learning::FeedbackKind;
use tomo_core::shizuka::mode::Mode;

pub(crate) enum Msg {
    Command(Command),
    AskNow,
}

pub struct Service {
    on: Arc<AtomicBool>,
    tx: Mutex<Sender<Msg>>,
    status: Arc<Mutex<Value>>,
    pub question: Mutex<Option<Question>>,
    server: Mutex<Option<Arc<tiny_http::Server>>>,
}

impl Service {
    pub fn start(handle: &AppHandle) -> Service {
        let (tx, rx) = channel();
        let (on, status) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Value::Null)));
        let (h, o, s) = (handle.clone(), on.clone(), status.clone());
        std::thread::spawn(move || run::run(&h, &o, &rx, &s));
        Service {
            on,
            tx: Mutex::new(tx),
            status,
            question: Mutex::new(None),
            server: Mutex::new(None),
        }
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    /// Switching on starts the control loop and the status API; off stops both and touches nothing.
    pub fn set_on(&self, handle: &AppHandle, on: bool) {
        if self.on.swap(on, Ordering::SeqCst) == on {
            return;
        }
        let mut server = lock(&self.server);
        match (on, server.take()) {
            (true, _) => *server = server::start(handle.clone()),
            (false, Some(s)) => s.unblock(),
            (false, None) => {}
        }
    }

    pub fn status(&self) -> Value {
        lock(&self.status).clone()
    }

    /// Commands by the names the Python Shizuka's API used; ignored while the section is off.
    pub fn dispatch(&self, handle: &AppHandle, name: &str, value: Option<&str>) -> Result<(), String> {
        let cmd = match (name, value) {
            ("show", _) => {
                popup::show(handle);
                return Ok(());
            }
            ("quit", _) => {
                handle.exit(0);
                return Ok(());
            }
            ("ask", _) => return self.send(Msg::AskNow),
            ("cycle", _) => Command::Cycle,
            ("mode", Some(v)) => Command::Mode(Mode::parse(v).ok_or("unknown mode")?),
            ("output", Some(v)) => Command::Output(OutputKind::parse(v).ok_or("unknown output kind")?),
            ("questions", Some(v)) => Command::Ask(v == "true"),
            (name, _) => Command::Feedback(FeedbackKind::parse(name).ok_or("unknown command")?),
        };
        self.send(Msg::Command(cmd))
    }

    fn send(&self, msg: Msg) -> Result<(), String> {
        if !self.is_on() {
            return Err("Shizuka is off in Tomo".into());
        }
        lock(&self.tx).send(msg).map_err(|e| e.to_string())
    }
}

/// The bridge's readings for the pop-up, also while the section is off (read-only).
pub fn telemetry() -> Option<Telemetry> {
    bridge::telemetry(crate::win::now())
}
