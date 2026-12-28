//! `.dwriter` project files: a small JSON file in a project folder.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io;
use std::path::{Path, PathBuf};
use suite_i18n::tr;

pub const EXTENSION: &str = "dwriter";
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{}", tr!("Couldn't read or write {path}: {error}", path = path.display(), error = source))]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{}", tr!("{path} is not a valid Sumi project file: {error}", path = path.display(), error = source))]
    Invalid {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

/// Contents of a project file. Keys Sumi does not know are kept in `extra`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
    #[serde(default = "format_version")]
    pub writer: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn format_version() -> u32 {
    FORMAT_VERSION
}

/// Last open files of a project, as absolute paths.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub open: Vec<PathBuf>,
    pub active: Option<PathBuf>,
}

impl Default for ProjectFile {
    fn default() -> Self {
        Self {
            writer: FORMAT_VERSION,
            build_command: None,
            open: Vec::new(),
            active: None,
            extra: Map::new(),
        }
    }
}

pub fn is_project_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// The project file in `dir` (not in subfolders); the first by name if there are several.
pub fn find_in(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && is_project_file(p))
        .collect();
    found.sort();
    found.into_iter().next()
}

pub fn read(path: &Path) -> Result<ProjectFile, ProjectError> {
    let text = std::fs::read_to_string(path).map_err(|source| ProjectError::Io { path: path.into(), source })?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|source| ProjectError::Invalid { path: path.into(), source })
}

/// Writes the project file if its content changed. Returns whether it wrote.
pub fn write(path: &Path, project: &ProjectFile) -> Result<bool, ProjectError> {
    let text = serde_json::to_string_pretty(project).expect("project files always serialize") + "\n";
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    std::fs::write(path, text).map_err(|source| ProjectError::Io { path: path.into(), source })?;
    Ok(true)
}

/// Makes `dir` a project: writes `<folder name>.dwriter`, or returns the project file it already has.
pub fn create(dir: &Path) -> Result<PathBuf, ProjectError> {
    if let Some(existing) = find_in(dir) {
        return Ok(existing);
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "project".into());
    let path = dir.join(format!("{name}.{EXTENSION}"));
    write(&path, &ProjectFile::default())?;
    Ok(path)
}

/// `root`-relative path with `/` separators, or `None` when `path` is outside `root`.
fn relative(root: &Path, path: &Path) -> Option<String> {
    let root = crate::access::normalize(root);
    let path = crate::access::normalize(path);
    if !crate::access::is_inside(&root, &path) {
        return None;
    }
    let rel: Vec<String> = path
        .components()
        .skip(root.components().count())
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!rel.is_empty()).then(|| rel.join("/"))
}

fn absolute(root: &Path, rel: &str) -> Option<PathBuf> {
    let path = crate::access::normalize(&root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)));
    crate::access::is_inside(root, &path).then_some(path)
}

impl ProjectFile {
    /// The stored session as absolute paths. Entries that point outside `root` are skipped.
    pub fn session(&self, root: &Path) -> Session {
        Session {
            open: self.open.iter().filter_map(|r| absolute(root, r)).collect(),
            active: self.active.as_deref().and_then(|r| absolute(root, r)),
        }
    }

    /// Stores the session relative to `root`. Files outside the project are left out.
    pub fn set_session(&mut self, root: &Path, open: &[PathBuf], active: Option<&Path>) {
        self.open = open.iter().filter_map(|p| relative(root, p)).collect();
        self.active = active.and_then(|p| relative(root, p));
    }
}
