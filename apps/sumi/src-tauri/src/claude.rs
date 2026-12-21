//! The Claude panel: Claude Code (`claude`) in a pseudo console, started in the open folder.
//! Its output reaches the window as `claude:data`; `claude:exit` says the session ended.
//! Events carry the session id the window chose, so output of an old session is ignored.

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::Path;
use tauri::{AppHandle, Emitter};

pub struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}

#[derive(Clone, Serialize)]
struct Data {
    id: u32,
    data: String,
}

#[derive(Clone, Serialize)]
struct Exit {
    id: u32,
    code: u32,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows: rows.max(5),
        cols: cols.max(20),
        pixel_width: 0,
        pixel_height: 0,
    }
}

pub fn start(handle: &AppHandle, id: u32, root: &Path, program: &str, cols: u16, rows: u16) -> Result<Session, String> {
    let pair = native_pty_system().openpty(size(cols, rows)).map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new(program);
    cmd.cwd(root);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let killer = child.clone_killer();
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

    let h = handle.clone();
    std::thread::spawn(move || {
        let (mut buf, mut carry) = ([0u8; 8192], Vec::new());
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            carry.extend_from_slice(&buf[..n]);
            let data = writer_core::utf8::take_complete(&mut carry);
            if !data.is_empty() {
                let _ = h.emit("claude:data", Data { id, data });
            }
        }
    });
    let h = handle.clone();
    std::thread::spawn(move || {
        let code = child.wait().map_or(1, |s| s.exit_code());
        let _ = h.emit("claude:exit", Exit { id, code });
    });
    Ok(Session {
        master: pair.master,
        writer,
        killer,
    })
}

impl Session {
    pub fn write(&mut self, data: &str) -> std::io::Result<()> {
        self.writer.write_all(data.as_bytes())?;
        self.writer.flush()
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        self.master.resize(size(cols, rows)).map_err(|e| e.to_string())
    }
}
