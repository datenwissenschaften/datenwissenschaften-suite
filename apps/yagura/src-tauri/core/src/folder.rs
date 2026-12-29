//! Reads the evidence folder. Nothing in here writes.

use crate::contract::{is_name, parse, Content, Place, MAX_BYTES, STATUS};
use chrono::NaiveDate;
use std::collections::HashMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use suite_i18n::tr;

/// shortcut: a category shows its newest 400 days, raise it when a longer history is needed.
const MAX_DAYS: usize = 400;

type Read = Result<Arc<Content>, String>;

#[derive(Debug, Clone)]
pub struct Entry {
    pub place: Place,
    /// What the file says, or why it is unreadable.
    pub content: Read,
}

/// The folder as last read.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Why nothing could be read at all.
    pub error: Option<String>,
    pub entries: Vec<Entry>,
}

/// Remembers what it read, so a refresh only opens files that changed.
#[derive(Debug, Default)]
pub struct Reader {
    cache: HashMap<PathBuf, (SystemTime, u64, Read)>,
}

impl Reader {
    pub fn read(&mut self, root: Option<&Path>) -> Snapshot {
        let failed = |error: String| Snapshot {
            error: Some(error),
            entries: Vec::new(),
        };
        let Some(root) = root else {
            return failed(tr!("no folder is chosen in Settings"));
        };
        if let Err(e) = std::fs::read_dir(root) {
            return failed(e.to_string());
        }
        let mut before = std::mem::take(&mut self.cache);
        let mut entries = Vec::new();
        for (place, path, unlisted) in places(root) {
            let content = match unlisted {
                Some(error) => Err(error),
                None => self.file(&place, path, &mut before),
            };
            entries.push(Entry { place, content });
        }
        Snapshot { error: None, entries }
    }

    fn file(&mut self, place: &Place, path: PathBuf, before: &mut HashMap<PathBuf, (SystemTime, u64, Read)>) -> Read {
        let stamp = std::fs::metadata(&path).and_then(|m| Ok((m.modified()?, m.len()))).map_err(|e| e.to_string())?;
        let known = before.remove(&path).filter(|(at, len, _)| (*at, *len) == stamp);
        let content = match known {
            Some((_, _, content)) => content,
            // A file that can't be opened now (locked, not synced yet) is tried again at the next refresh.
            None => parse(place, &bytes(&path)?).map(Arc::new),
        };
        self.cache.insert(path, (stamp.0, stamp.1, content.clone()));
        content
    }
}

fn bytes(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(tr!("larger than {size} MB", size = MAX_BYTES / 1024 / 1024));
    }
    Ok(bytes)
}

/// The newest file of a category.
pub fn newest(root: &Path, key: &str) -> Option<PathBuf> {
    // Days come newest first.
    let found = places(root).into_iter().find(|(place, _, unlisted)| unlisted.is_none() && place.key() == key);
    found.map(|(_, path, _)| path)
}

/// Every file of the contract below `root`, and folders that can't be listed (with why).
fn places(root: &Path) -> Vec<(Place, PathBuf, Option<String>)> {
    let mut found = Vec::new();
    let place = |evidence, category: &str, name: &str| Place {
        evidence,
        category: category.into(),
        name: name.into(),
    };
    for category in STATUS {
        let file = root.join("status").join(format!("{category}.json"));
        if file.is_file() {
            found.push((place(false, category, ""), file, None));
        }
        match names(&root.join("status").join(category)) {
            Ok(hosts) => found.extend(
                hosts
                    .into_iter()
                    .filter(|(h, _)| is_name(h))
                    .map(|(h, path)| (place(false, category, &h), path, None)),
            ),
            Err(e) => found.push((place(false, category, ""), root.into(), Some(e))),
        }
    }
    let categories = match std::fs::read_dir(root.join("evidence")) {
        Ok(dir) => dir.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).collect(),
        Err(_) => Vec::new(), // every expected category is missing then
    };
    for dir in categories {
        let Some(category) = dir.file_name().to_str().filter(|n| is_name(n)).map(String::from) else {
            continue;
        };
        match names(&dir.path()) {
            Ok(mut days) => {
                days.retain(|(day, _)| day.len() == 10 && day.parse::<NaiveDate>().is_ok());
                days.sort_by(|a, b| b.0.cmp(&a.0));
                found.extend(days.into_iter().take(MAX_DAYS).map(|(day, path)| (place(true, &category, &day), path, None)));
            }
            Err(e) => found.push((place(true, &category, ""), dir.path(), Some(e))),
        }
    }
    found
}

/// The `.json` files in a folder by name; a folder that isn't there has none.
fn names(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let files = entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()));
    Ok(files
        .filter_map(|e| Some((e.file_name().to_str()?.strip_suffix(".json")?.to_string(), e.path())))
        .collect())
}
