//! How a project is built: detection in order of preference, then the process to run.

use serde::Serialize;
use std::path::{Path, PathBuf};
use suite_i18n::tr;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Build {
    Custom { label: String, command: String },
    Script { label: String, file: String },
    Make { label: String },
    Defaults { label: String, file: String },
}

impl Build {
    pub fn label(&self) -> &str {
        match self {
            Build::Custom { label, .. } | Build::Script { label, .. } | Build::Make { label } | Build::Defaults { label, .. } => label,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub root: String,
    pub build: Option<Build>,
    pub defaults: Vec<String>,
    pub filters: Vec<String>,
    pub templates: Vec<String>,
    pub pandoc: Option<String>,
    pub project_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Invocation {
    /// Run a program with arguments.
    Direct { program: String, args: Vec<String> },
    /// Run a command line through cmd.exe (custom commands).
    Shell { command: String },
}

/// What to run, plus a folder that must exist first.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub invocation: Invocation,
    pub create_dir: Option<PathBuf>,
}

impl Invocation {
    /// The command as shown in the build log.
    pub fn display(&self) -> String {
        match self {
            Invocation::Shell { command } => command.clone(),
            Invocation::Direct { program, args } => std::iter::once(program)
                .chain(args)
                .map(|a| if a.contains(char::is_whitespace) { format!("\"{a}\"") } else { a.clone() })
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

const SCRIPTS: &[&str] = &["build.ps1", "build.cmd", "build.sh"];

/// Works out how `dir` is built, in order of preference: custom command, build script,
/// Makefile (when make is installed), pandoc defaults file. `None` means the single-file fallback.
pub fn detect(dir: &Path, custom: Option<&str>, make_available: bool) -> ProjectInfo {
    let mut info = ProjectInfo {
        root: dir.to_string_lossy().into_owned(),
        build: None,
        defaults: Vec::new(),
        filters: Vec::new(),
        templates: Vec::new(),
        pandoc: None,
        project_file: crate::project::find_in(dir).map(|p| p.to_string_lossy().into_owned()),
    };
    collect_ingredients(dir, dir, 0, &mut info);

    info.build = if let Some(command) = custom.filter(|c| !c.trim().is_empty()) {
        Some(Build::Custom {
            label: tr!("Custom command"),
            command: command.into(),
        })
    } else if let Some(script) = SCRIPTS.iter().find(|s| dir.join(s).is_file()) {
        Some(Build::Script {
            label: (*script).into(),
            file: (*script).into(),
        })
    } else if dir.join("Makefile").is_file() && make_available {
        Some(Build::Make { label: "make".into() })
    } else {
        info.defaults.first().map(|file| {
            let name = Path::new(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Build::Defaults {
                label: format!("pandoc -d {name}"),
                file: file.clone(),
            }
        })
    };
    info
}

/// Lua filters, pandoc defaults files and templates up to three folders deep.
fn collect_ingredients(root: &Path, dir: &Path, depth: usize, info: &mut ProjectInfo) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if crate::tree::is_ignored(&name) {
            continue;
        }
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            collect_ingredients(root, &path, depth + 1, info);
            continue;
        }
        let lower = name.to_lowercase();
        let text = path.to_string_lossy().into_owned();
        let ext = lower.rsplit_once('.').map_or("", |(_, e)| e);
        let in_templates = path
            .strip_prefix(root)
            .is_ok_and(|rel| rel.to_string_lossy().to_lowercase().contains("template"));
        if ext == "lua" {
            info.filters.push(text);
        } else if (lower.starts_with("defaults") || lower.contains(".defaults.")) && matches!(ext, "yaml" | "yml") {
            info.defaults.push(text);
        } else if in_templates && matches!(ext, "latex" | "tex" | "html" | "html5" | "typst" | "context") {
            info.templates.push(text);
        }
    }
}

/// The process that builds the project. `file` is the file open in the editor, if any.
pub fn plan(info: &ProjectInfo, file: Option<&Path>) -> Option<Plan> {
    let root = Path::new(&info.root);
    let direct = |program: &str, args: Vec<String>| Plan {
        invocation: Invocation::Direct { program: program.into(), args },
        create_dir: None,
    };
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let stem = file.and_then(Path::file_stem).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    match &info.build {
        Some(Build::Custom { command, .. }) => {
            let command = command
                .replace("{file}", &file.map(|f| format!("\"{}\"", f.display())).unwrap_or_default())
                .replace("{name}", &stem)
                .replace("{root}", &format!("\"{}\"", root.display()));
            Some(Plan {
                invocation: Invocation::Shell { command },
                create_dir: None,
            })
        }
        Some(Build::Script { file: script, .. }) => {
            let script = text(&root.join(script));
            Some(if script.ends_with(".ps1") {
                direct(
                    "powershell.exe",
                    ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]
                        .map(String::from)
                        .into_iter()
                        .chain([script])
                        .collect(),
                )
            } else if script.ends_with(".cmd") {
                direct("cmd.exe", vec!["/c".into(), script])
            } else {
                direct("bash", vec![script])
            })
        }
        Some(Build::Make { .. }) => Some(direct("make", Vec::new())),
        Some(Build::Defaults { file: defaults, .. }) => Some(direct(
            "pandoc",
            ["-d".to_string(), defaults.clone()].into_iter().chain(file.map(text)).collect(),
        )),
        None => {
            let file = file?;
            let out_dir = root.join("output");
            let dir = file.parent().map(text).unwrap_or_default();
            let args = vec![
                text(file),
                "--resource-path".into(),
                format!("{dir};{}", root.display()),
                "-o".into(),
                text(&out_dir.join(format!("{stem}.pdf"))),
            ];
            Some(Plan {
                create_dir: Some(out_dir),
                ..direct("pandoc", args)
            })
        }
    }
}
