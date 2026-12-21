//! What a path opens as: a project, a plain folder or a Markdown file.

use crate::project;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    Project { root: PathBuf, file: PathBuf },
    Folder { root: PathBuf },
    Markdown { path: PathBuf },
    Unsupported { path: PathBuf },
}

pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown"];

pub fn is_markdown(path: &Path) -> bool {
    path.extension().is_some_and(|e| MARKDOWN_EXTENSIONS.iter().any(|m| e.eq_ignore_ascii_case(m)))
}

pub fn classify(path: &Path) -> Target {
    let path = crate::access::normalize(path);
    if path.is_dir() {
        return match project::find_in(&path) {
            Some(file) => Target::Project { root: path, file },
            None => Target::Folder { root: path },
        };
    }
    if path.is_file() && project::is_project_file(&path) {
        if let Some(root) = path.parent() {
            return Target::Project {
                root: root.to_path_buf(),
                file: path,
            };
        }
    }
    if path.is_file() && is_markdown(&path) {
        return Target::Markdown { path };
    }
    Target::Unsupported { path }
}

/// Paths given on a command line, resolved against `cwd`; flags, empty arguments and missing
/// paths are dropped.
pub fn from_args(args: &[String], cwd: &Path) -> Vec<PathBuf> {
    args.iter()
        .skip(1)
        .filter(|a| !a.trim().is_empty() && !a.starts_with('-'))
        .map(|a| crate::access::normalize(&cwd.join(a)))
        .filter(|p| p.exists())
        .collect()
}
