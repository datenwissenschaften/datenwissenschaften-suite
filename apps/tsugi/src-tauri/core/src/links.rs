//! The files a todo's notes name in backticks. Notes may come from a mail, so a link never leaves this computer and never
//! runs a program.

use serde::Serialize;
use std::path::{Component, Path, PathBuf};

/// What opens in its program. Anything else is only shown in its folder: it might run.
const DOCUMENTS: [&str; 14] = [
    "md", "txt", "csv", "json", "log", "pdf", "docx", "xlsx", "pptx", "odt", "ods", "png", "jpg", "jpeg",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    /// As the notes say it.
    pub text: String,
    pub path: PathBuf,
}

/// The files and folders that exist, each once.
pub fn links(folder: &Path, notes: &str) -> Vec<Link> {
    let mut found: Vec<Link> = Vec::new();
    // Every other piece between backticks is inside a pair.
    for line in notes.lines() {
        let pieces: Vec<&str> = line.split('`').collect();
        for text in pieces.iter().skip(1).step_by(2).take(pieces.len().saturating_sub(1) / 2) {
            if let Some(path) = find(folder, text).filter(|p| found.iter().all(|l| l.path != *p)) {
                found.push(Link { text: text.to_string(), path });
            }
        }
    }
    found
}

/// The file `text` names: by its full path, or below the todo folder, the folder around it or one of that one's folders.
pub fn find(folder: &Path, text: &str) -> Option<PathBuf> {
    let text = text.trim().replace('/', "\\");
    let bytes = text.as_bytes();
    let full = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && &bytes[1..3] == b":\\";
    let rest = if full { &text[3..] } else { &text[..] };
    let plain = !rest.is_empty() && !rest.starts_with('\\') && !rest.contains(':') && Path::new(rest).components().all(|c| matches!(c, Component::Normal(_)));
    // A lone word such as `ISMS` is no path.
    if !plain || !rest.contains(['\\', '.']) && !full {
        return None;
    }
    if full {
        return Some(PathBuf::from(text)).filter(|p| p.exists());
    }
    let around = folder.parent();
    let mut beside: Vec<PathBuf> = around
        .and_then(|dir| dir.read_dir().ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_dir())
        .collect();
    beside.sort();
    let mut places = vec![folder.to_path_buf()];
    places.extend(around.map(Path::to_path_buf));
    places.extend(beside);
    places.into_iter().map(|dir| dir.join(rest)).find(|path| path.exists())
}

/// Whether the file opens in its program; a folder does too.
pub fn opens(path: &Path) -> bool {
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
    path.is_dir() || DOCUMENTS.contains(&kind.as_str())
}
