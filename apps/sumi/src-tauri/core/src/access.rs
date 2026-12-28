//! Which files the window may touch: the open project, plus Markdown files opened on their own.

use std::path::{Component, Path, PathBuf};
use suite_i18n::tr;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum AccessError {
    #[error("{}", tr!("Path outside the open folder: {path}", path = .0.display()))]
    Outside(PathBuf),
}

/// Resolves `.` and `..` without touching the disk.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(c);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Whether `path` is `root` or below it. Windows paths compare case-insensitively.
pub fn is_inside(root: &Path, path: &Path) -> bool {
    let key = |p: &Path| -> Vec<String> { normalize(p).components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect() };
    let (root, path) = (key(root), key(path));
    path.len() >= root.len() && path[..root.len()] == root[..]
}

#[derive(Debug, Default)]
pub struct Access {
    root: Option<PathBuf>,
    loose: Vec<PathBuf>,
}

impl Access {
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Opens another project (or none). Loose files from before are forgotten.
    pub fn set_root(&mut self, root: Option<PathBuf>) {
        self.root = root.map(|r| normalize(&r));
        self.loose.clear();
    }

    pub fn allow_file(&mut self, path: &Path) -> PathBuf {
        let path = normalize(path);
        if !self.loose.iter().any(|p| is_inside(p, &path)) {
            self.loose.push(path.clone());
        }
        path
    }

    /// Reading and writing: files in the project or opened loose files.
    pub fn check_edit(&self, path: &Path) -> Result<PathBuf, AccessError> {
        let path = normalize(path);
        if self.loose.iter().any(|p| is_inside(p, &path)) {
            return Ok(path);
        }
        self.check_manage(&path)
    }

    /// Creating, renaming and deleting: only inside the project.
    pub fn check_manage(&self, path: &Path) -> Result<PathBuf, AccessError> {
        let path = normalize(path);
        match &self.root {
            Some(root) if is_inside(root, &path) => Ok(path),
            _ => Err(AccessError::Outside(path)),
        }
    }
}
