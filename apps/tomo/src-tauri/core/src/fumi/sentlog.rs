//! The sent-log: one line per forwarded part (`sha256 \t vendor \t date \t mailbox`), so the same invoice
//! never goes to Xolo twice, whichever mailbox or folder it turns up in.

use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use suite_i18n::tr;

#[derive(Debug, Default)]
pub struct SentLog {
    path: Option<PathBuf>,
    hashes: HashSet<String>,
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

impl SentLog {
    /// A log kept only in memory (tests).
    pub fn memory() -> SentLog {
        SentLog::default()
    }

    /// Reads the log file; a missing file is an empty log.
    pub fn open(path: PathBuf) -> Result<SentLog, String> {
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(tr!("Fumi sent-log {file}: {error}", file = path.display(), error = e)),
        };
        let hashes = text
            .lines()
            .filter_map(|l| l.split('\t').next())
            .filter(|h| h.len() == 64)
            .map(str::to_string)
            .collect();
        Ok(SentLog { path: Some(path), hashes })
    }

    pub fn contains(&self, hash: &str) -> bool {
        self.hashes.contains(hash)
    }

    pub fn len(&self) -> usize {
        self.hashes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hashes.is_empty()
    }

    /// Records a sent part; the file is appended before the hash counts, so a crash never forgets a send.
    pub fn add(&mut self, hash: &str, vendor: &str, date: &str, mailbox: &str) -> Result<(), String> {
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| tr!("Fumi sent-log: {error}", error = e))?;
            }
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .map_err(|e| tr!("Fumi sent-log: {error}", error = e))?;
            writeln!(f, "{hash}\t{vendor}\t{date}\t{mailbox}").map_err(|e| tr!("Fumi sent-log: {error}", error = e))?;
        }
        self.hashes.insert(hash.to_string());
        Ok(())
    }
}
