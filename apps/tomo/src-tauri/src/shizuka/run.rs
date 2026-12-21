//! Shizuka's loop thread: commands as they come, a tick every 2 s while the section is on.

use super::engine::Engine;
use super::{ask, Msg};
use crate::state::lock;
use crate::tray;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::AppHandle;

const TICK: Duration = Duration::from_secs(2);

pub fn run(handle: &AppHandle, on: &AtomicBool, rx: &Receiver<Msg>, status: &Mutex<Value>) {
    crate::win::com_init();
    let mut engine: Option<Engine> = None;
    loop {
        let until = Instant::now() + TICK;
        loop {
            match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(msg) => engine.iter_mut().for_each(|e| handle_msg(handle, e, &msg)),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if !on.load(Ordering::SeqCst) {
            // Off: drop the engine (it holds no state the files don't), touch nothing.
            if engine.take().is_some() {
                *lock(status) = Value::Null;
                tray::set_tier(handle, None, String::new());
                crate::log::line("Shizuka off");
            }
            continue;
        }
        let e = engine.get_or_insert_with(Engine::start);
        e.tick(handle);
        let snapshot = e.ctl.status();
        tray::set_tier(handle, Some(e.ctl.tier()), tray::fan_tip(&snapshot));
        *lock(status) = snapshot;
    }
}

fn handle_msg(handle: &AppHandle, engine: &mut Engine, msg: &Msg) {
    match msg {
        Msg::Command(cmd) => engine.command(handle, cmd.clone()),
        Msg::AskNow => engine.ctl.question().into_iter().for_each(|q| ask::show(handle, q)),
    }
}
