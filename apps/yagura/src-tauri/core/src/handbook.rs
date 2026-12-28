//! The ISMS handbook: one PDF built from Markdown files elsewhere. Yagura shows it and says when it is out of date.

use crate::settings::Settings;
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::fs::File;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::Path;
use suite_i18n::tr;
use walkdir::{DirEntry, WalkDir};

const MAX_BYTES: u64 = 100 * 1024 * 1024;
const MAX_NOTE: u64 = 4096;
const MAX_DEPTH: usize = 12;

#[derive(Debug, Clone, Serialize)]
pub struct Handbook {
    /// Why the PDF can't be shown.
    pub error: Option<String>,
    pub built_at: Option<DateTime<Utc>>,
    /// Source files newer than the PDF, newest first (at most 5), and how many there are.
    pub newer: Vec<String>,
    pub newer_count: usize,
    pub sources_error: Option<String>,
    /// The note of a build that failed: the PDF is then the last one that worked.
    pub build_error: Option<String>,
}

/// The whole PDF, or why it can't be shown. The file is closed again at once, so a new build can replace it.
pub fn load(pdf: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    open(pdf)?.read_to_end(&mut bytes).map_err(unreadable)?;
    Ok(bytes)
}

/// Opens a PDF that looks whole. A PDF ends with %%EOF; one that is still being written doesn't.
fn open(pdf: &Path) -> Result<File, String> {
    let mut file = File::open(pdf).map_err(unreadable)?;
    let size = file.metadata().map_err(unreadable)?.len();
    if size > MAX_BYTES {
        return Err(tr!("the PDF is larger than {size} MB", size = MAX_BYTES / 1024 / 1024));
    }
    let (mut start, mut end) = (Vec::new(), Vec::new());
    (&file).take(5).read_to_end(&mut start).map_err(unreadable)?;
    file.seek(SeekFrom::Start(size.saturating_sub(1024))).map_err(unreadable)?;
    file.read_to_end(&mut end).map_err(unreadable)?;
    if start != b"%PDF-" || !end.windows(5).any(|w| w == b"%%EOF") {
        return Err(tr!("not a complete PDF (it may still be being written)"));
    }
    file.rewind().map_err(unreadable)?;
    Ok(file)
}

fn unreadable(e: std::io::Error) -> String {
    tr!("the PDF can't be read: {error}", error = e)
}

/// What the failed build's note says, `None` without a note.
fn build_error(note: &Path) -> Option<String> {
    let mut text = Vec::new();
    match File::open(note).and_then(|f| f.take(MAX_NOTE).read_to_end(&mut text)) {
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) => Some(tr!("the build's error note can't be read: {error}", error = e)),
        Ok(_) => Some(tr!("the last build failed: {error}", error = String::from_utf8_lossy(&text).trim())),
    }
}

/// `None` when no handbook is chosen.
pub fn check(settings: &Settings) -> Option<Handbook> {
    let pdf = settings.handbook.as_deref()?;
    let modified = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let built = modified(pdf);
    let mut newer = Vec::new();
    let mut sources_error = None;
    if let Some(dir) = &settings.handbook_sources {
        // What the build writes is no source: `_build` folders and the folder below `dir` that holds the PDF.
        let generated = |e: &DirEntry| e.depth() > 0 && e.file_type().is_dir() && (e.file_name() == "_build" || pdf.starts_with(e.path()));
        // No links are followed, so this stays below the folder.
        for entry in WalkDir::new(dir).max_depth(MAX_DEPTH).into_iter().filter_entry(|e| !generated(e)) {
            match entry {
                Ok(e) if e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) => {
                    let at = modified(e.path());
                    if built.is_some() && at > built {
                        newer.push((at, e.path().strip_prefix(dir).unwrap_or(e.path()).display().to_string()));
                    }
                }
                Ok(_) => {}
                Err(e) => sources_error = Some(tr!("the source folder can't be read: {error}", error = e)),
            }
        }
    }
    newer.sort_by(|a, b| b.cmp(a));
    Some(Handbook {
        error: open(pdf).err(),
        built_at: built.map(DateTime::from),
        newer_count: newer.len(),
        newer: newer.into_iter().take(5).map(|(_, name)| name).collect(),
        sources_error,
        build_error: settings.handbook_error.as_deref().and_then(build_error),
    })
}
