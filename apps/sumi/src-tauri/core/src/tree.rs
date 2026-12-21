//! The sidebar's file tree.

use serde::Serialize;
use std::cmp::Ordering;
use std::path::Path;

pub const IGNORED: &[&str] = &[".git", "node_modules", ".DS_Store", "Thumbs.db", "desktop.ini", ".vs", ".idea"];
pub const MAX_ENTRIES: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Node {
    Dir { name: String, path: String, children: Vec<Node> },
    File { name: String, path: String, mtime: f64 },
}

impl Node {
    pub fn name(&self) -> &str {
        match self {
            Node::Dir { name, .. } | Node::File { name, .. } => name,
        }
    }
}

pub fn is_ignored(name: &str) -> bool {
    IGNORED.contains(&name)
}

/// Case-insensitive order in which digit runs compare as numbers (ch2 < ch10).
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut a, mut b) = (a.as_str(), b.as_str());
    loop {
        let (Some(ca), Some(cb)) = (a.chars().next(), b.chars().next()) else {
            return a.len().cmp(&b.len());
        };
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let da = a.len() - a.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let db = b.len() - b.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let (na, nb) = (a[..da].trim_start_matches('0'), b[..db].trim_start_matches('0'));
            let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if ord != Ordering::Equal {
                return ord;
            }
            (a, b) = (&a[da..], &b[db..]);
        } else {
            if ca != cb {
                return ca.cmp(&cb);
            }
            (a, b) = (&a[ca.len_utf8()..], &b[cb.len_utf8()..]);
        }
    }
}

/// Folders first, then files, in natural order. Stops after `MAX_ENTRIES` entries.
pub fn read_tree(dir: &Path) -> Vec<Node> {
    read_level(dir, &mut 0)
}

fn read_level(dir: &Path, count: &mut usize) -> Vec<Node> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut entries: Vec<(String, std::path::PathBuf, bool)> = entries
        .filter_map(Result::ok)
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path(), e.file_type().is_ok_and(|t| t.is_dir())))
        .filter(|(name, _, _)| !is_ignored(name))
        .collect();
    entries.sort_by(|(na, _, da), (nb, _, db)| db.cmp(da).then_with(|| natural_cmp(na, nb)));
    let mut out = Vec::new();
    for (name, path, is_dir) in entries {
        *count += 1;
        if *count > MAX_ENTRIES {
            break;
        }
        let path_text = path.to_string_lossy().into_owned();
        if is_dir {
            out.push(Node::Dir {
                name,
                path: path_text,
                children: read_level(&path, count),
            });
        } else {
            let mtime = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0.0, |d| d.as_secs_f64() * 1000.0);
            out.push(Node::File { name, path: path_text, mtime });
        }
    }
    out
}
