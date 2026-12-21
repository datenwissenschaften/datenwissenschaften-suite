//! A small rotating log: `%LOCALAPPDATA%\com.datenwissenschaften.tomo\tomo.log`.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

const MAX_BYTES: u64 = 512 * 1024;
static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn init(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = FILE.set(dir.join("tomo.log"));
}

pub fn line(msg: &str) {
    let Some(path) = FILE.get() else { return eprintln!("{msg}") };
    if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(path, path.with_extension("log.old"));
    }
    let stamp = crate::win::local_time().1;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{stamp} {msg}");
    }
}
