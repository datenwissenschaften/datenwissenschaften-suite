//! Sumi's window: Tauri commands over the rules in `sumi-core`, plus the file watcher,
//! build processes, dialogs and settings. The UI lives in `../src` (CodeMirror in WebView2).

mod claude;
mod settings;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use serde_json::Value;
use settings::Settings;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use suite_i18n::tr;
use sumi_core::access::Access;
use sumi_core::pipeline::{self, Invocation, ProjectInfo};
use sumi_core::target::{self, Target};
use sumi_core::{envpath, project, sign, tree};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, State, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

const MAIN: &str = "main";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

struct App {
    access: Mutex<Access>,
    watcher: Mutex<Option<RecommendedWatcher>>,
    /// Process id of the running build; 0 while it is starting.
    build_pid: Mutex<Option<u32>>,
    settings: Mutex<Settings>,
    /// The Claude panel's session; dropping it ends Claude Code.
    claude: Mutex<Option<claude::Session>>,
}

impl App {
    fn claude(&self) -> MutexGuard<'_, Option<claude::Session>> {
        self.claude.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn settings(&self) -> MutexGuard<'_, Settings> {
        self.settings.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn access(&self) -> MutexGuard<'_, Access> {
        self.access.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn root(&self) -> Option<PathBuf> {
        self.access().root().map(Path::to_path_buf)
    }
}

fn text(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn quiet(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

fn theme_of(name: Option<&str>) -> Option<Theme> {
    match name {
        Some("light") => Some(Theme::Light),
        Some("dark") => Some(Theme::Dark),
        _ => None,
    }
}

// ------------------------------------------------------------------ PATH

/// Windows hands a process the PATH of whoever launched it, which is stale if pandoc or TeX
/// were installed after that. Re-read the user and machine PATH and add the usual pandoc,
/// MiKTeX and TeX Live folders so builds find their tools.
fn refresh_path() {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let read = |hive, key: &str| {
        let raw = RegKey::predef(hive)
            .open_subkey(key)
            .and_then(|k| k.get_value::<String, _>("Path"))
            .unwrap_or_default();
        envpath::expand(&raw, |n| std::env::var(n).ok())
    };
    let env = |n: &str| std::env::var(n).ok().map(PathBuf::from);
    let mut known: Vec<PathBuf> = Vec::new();
    if let Some(local) = env("LOCALAPPDATA") {
        known.push(local.join("Pandoc"));
        known.push(local.join(r"Programs\MiKTeX\miktex\bin\x64"));
    }
    for programs in [env("ProgramFiles"), env("ProgramFiles(x86)")].into_iter().flatten() {
        known.push(programs.join("Pandoc"));
        known.push(programs.join(r"MiKTeX\miktex\bin\x64"));
    }
    if let Ok(entries) = std::fs::read_dir(r"C:\texlive") {
        let mut years: Vec<String> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.len() == 4 && n.chars().all(|c| c.is_ascii_digit()))
            .collect();
        years.sort_by(|a, b| b.cmp(a));
        for year in years {
            for bin in ["windows", "win64", "win32"] {
                known.push(PathBuf::from(format!(r"C:\texlive\{year}\bin\{bin}")));
            }
        }
    }
    let known: Vec<String> = known.iter().filter(|p| p.is_dir()).map(|p| text(p)).collect();
    let machine = read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment");
    let user = read(HKEY_CURRENT_USER, "Environment");
    let current = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", envpath::merge(&[&machine, &user, &current, &known.join(";")]));
}

fn pandoc_version() -> Option<String> {
    let out = quiet("pandoc").arg("--version").output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default().to_string())
}

fn has_program(name: &str) -> bool {
    quiet("where")
        .arg(name)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

// ------------------------------------------------------------------ projects

/// A project file's build command wins; folders without one use the command from Settings.
fn custom_build(app: &App, dir: &Path) -> Option<String> {
    match project::find_in(dir) {
        Some(file) => project::read(&file).ok().and_then(|p| p.build_command),
        None => app.settings().custom_build(dir),
    }
}

fn detect(app: &App, dir: &Path) -> ProjectInfo {
    let mut info = pipeline::detect(dir, custom_build(app, dir).as_deref(), has_program("make"));
    info.pandoc = pandoc_version();
    info
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    root: String,
    name: String,
    tree: Vec<tree::Node>,
    project: ProjectInfo,
    /// Last session from the project file; `None` for plain folders.
    session: Option<SessionOut>,
}

#[derive(Serialize)]
struct SessionOut {
    files: Vec<String>,
    active: Option<String>,
}

fn watch(handle: &AppHandle, root: &Path) -> Option<RecommendedWatcher> {
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            for p in event.paths {
                let _ = tx.send(p);
            }
        }
    })
    .ok()?;
    watcher.watch(root, RecursiveMode::Recursive).ok()?;
    let (handle, root) = (handle.clone(), root.to_path_buf());
    // Batches changes until 250 ms pass without one. Ends when the watcher is dropped.
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut batch = vec![first];
            while let Ok(p) = rx.recv_timeout(Duration::from_millis(250)) {
                batch.push(p);
            }
            let mut paths: Vec<String> = batch
                .iter()
                .filter(|p| {
                    let first = p.strip_prefix(&root).ok().and_then(|r| r.components().next());
                    !first.is_some_and(|c| tree::is_ignored(&c.as_os_str().to_string_lossy()))
                })
                .map(|p| text(p))
                .collect();
            paths.sort();
            paths.dedup();
            if !paths.is_empty() {
                let _ = handle.emit("fs:changed", paths);
            }
        }
    });
    Some(watcher)
}

// ------------------------------------------------------------------ commands: settings

#[tauri::command]
fn settings_get(app: State<App>) -> Value {
    app.settings().value().clone()
}

#[tauri::command]
fn settings_set(window: WebviewWindow, app: State<App>, patch: Value) -> Value {
    let mut s = app.settings();
    s.merge(&patch);
    s.save();
    if patch.get("theme").is_some() {
        let _ = window.set_theme(theme_of(s.str("theme")));
    }
    s.value().clone()
}

#[tauri::command]
fn project_set_build_command(app: State<App>, dir: String, command: Option<String>) -> Res<ProjectInfo> {
    let dir = PathBuf::from(dir);
    let command = command.filter(|c| !c.trim().is_empty());
    match project::find_in(&dir) {
        Some(file) => {
            let mut pf = project::read(&file).map_err(err)?;
            pf.build_command = command;
            project::write(&file, &pf).map_err(err)?;
        }
        None => {
            let mut s = app.settings();
            s.set_custom_build(&dir, command.as_deref());
            s.save();
        }
    }
    Ok(detect(&app, &dir))
}

// ------------------------------------------------------------------ commands: opening

#[tauri::command]
async fn pick_folder(window: WebviewWindow) -> Option<String> {
    window
        .dialog()
        .file()
        .set_parent(&window)
        .blocking_pick_folder()
        .and_then(|f| f.into_path().ok())
        .map(|p| text(&p))
}

#[tauri::command]
async fn pick_project(window: WebviewWindow) -> Option<String> {
    let dialog = window
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(tr!("Sumi project"), &[project::EXTENSION]);
    dialog.blocking_pick_file().and_then(|f| f.into_path().ok()).map(|p| text(&p))
}

#[tauri::command]
async fn pick_markdown(window: WebviewWindow) -> Vec<String> {
    let dialog = window.dialog().file().set_parent(&window).add_filter("Markdown", target::MARKDOWN_EXTENSIONS);
    dialog
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .map(|p| text(&p))
        .collect()
}

/// Picks a folder and makes it a project. A build command set for that folder in Settings
/// moves into the new project file.
#[tauri::command]
async fn new_project(window: WebviewWindow, app: State<'_, App>) -> Res<Option<String>> {
    let Some(dir) = window
        .dialog()
        .file()
        .set_parent(&window)
        .blocking_pick_folder()
        .and_then(|f| f.into_path().ok())
    else {
        return Ok(None);
    };
    let file = project::create(&dir).map_err(err)?;
    let custom = app.settings().custom_build(&dir);
    if let Some(command) = custom {
        let mut pf = project::read(&file).map_err(err)?;
        if pf.build_command.is_none() {
            pf.build_command = Some(command);
            project::write(&file, &pf).map_err(err)?;
        }
    }
    Ok(Some(text(&file)))
}

#[tauri::command]
fn classify(path: String) -> Target {
    target::classify(Path::new(&path))
}

#[tauri::command]
fn open_folder(window: WebviewWindow, app: State<App>, root: String) -> Res<Opened> {
    let root = sumi_core::access::normalize(Path::new(&root));
    if !root.is_dir() {
        return Err(tr!("{path} is not a folder", path = root.display()));
    }
    let project_file = project::find_in(&root);
    let session = match &project_file {
        Some(file) => {
            let pf = project::read(file).map_err(err)?;
            let s = pf.session(&root);
            Some(SessionOut {
                files: s.open.iter().map(|p| text(p)).collect(),
                active: s.active.as_deref().map(text),
            })
        }
        None => None,
    };
    let name = project_file
        .as_deref()
        .and_then(Path::file_stem)
        .or_else(|| root.file_name())
        .map_or_else(|| text(&root), |n| n.to_string_lossy().into_owned());

    app.access().set_root(Some(root.clone()));
    *app.watcher.lock().unwrap_or_else(|e| e.into_inner()) = watch(window.app_handle(), &root);
    {
        let mut s = app.settings();
        s.remember_folder(&root);
        s.save();
    }
    let _ = window.set_title(&format!("{name} — Sumi"));
    Ok(Opened {
        root: text(&root),
        name,
        tree: tree::read_tree(&root),
        project: detect(&app, &root),
        session,
    })
}

/// Lets the window edit a Markdown file outside the open project.
#[tauri::command]
fn open_markdown(app: State<App>, path: String) -> Res<String> {
    match target::classify(Path::new(&path)) {
        Target::Markdown { path } => Ok(text(&app.access().allow_file(&path))),
        _ => Err(tr!("{path} is not a Markdown file", path = path)),
    }
}

/// What to open at start: paths from the command line, otherwise the last folder.
#[tauri::command]
fn initial_paths(app: State<App>) -> Vec<String> {
    let args: Vec<String> = std::env::args().collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let paths: Vec<String> = target::from_args(&args, &cwd).iter().map(|p| text(p)).collect();
    if !paths.is_empty() {
        return paths;
    }
    app.settings()
        .str("lastFolder")
        .filter(|d| Path::new(d).is_dir())
        .map(String::from)
        .into_iter()
        .collect()
}

#[tauri::command]
fn folder_tree(app: State<App>) -> Vec<tree::Node> {
    app.root().map(|r| tree::read_tree(&r)).unwrap_or_default()
}

#[tauri::command]
fn folder_project(app: State<App>) -> Option<ProjectInfo> {
    app.root().map(|r| detect(&app, &r))
}

/// Stores the open tabs in the project file, if the folder has one.
#[tauri::command]
fn session_save(app: State<App>, files: Vec<String>, active: Option<String>) -> Res<()> {
    let Some(root) = app.root() else { return Ok(()) };
    let Some(file) = project::find_in(&root) else { return Ok(()) };
    let mut pf = project::read(&file).map_err(err)?;
    let files: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
    pf.set_session(&root, &files, active.as_deref().map(Path::new));
    project::write(&file, &pf).map_err(err)?;
    Ok(())
}

// ------------------------------------------------------------------ commands: files

fn mtime_ms(path: &Path) -> f64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

#[tauri::command]
fn file_read(app: State<App>, path: String) -> Res<String> {
    let path = app.access().check_edit(Path::new(&path)).map_err(err)?;
    let bytes = std::fs::read(&path).map_err(err)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command]
fn file_write(app: State<App>, path: String, content: String) -> Res<f64> {
    let path = app.access().check_edit(Path::new(&path)).map_err(err)?;
    std::fs::write(&path, content).map_err(err)?;
    Ok(mtime_ms(&path))
}

fn name_of(p: &Path) -> String {
    p.file_name().map_or_else(|| text(p), |n| n.to_string_lossy().into_owned())
}

#[tauri::command]
fn file_create(app: State<App>, path: String, is_dir: bool) -> Res<String> {
    let path = app.access().check_manage(Path::new(&path)).map_err(err)?;
    if path.exists() {
        return Err(tr!("{name} already exists", name = name_of(&path)));
    }
    if is_dir {
        std::fs::create_dir_all(&path).map_err(err)?;
    } else {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(err)?;
        }
        std::fs::write(&path, "").map_err(err)?;
    }
    Ok(text(&path))
}

#[tauri::command]
fn file_rename(app: State<App>, from: String, to: String) -> Res<String> {
    let (from, to) = {
        let access = app.access();
        (
            access.check_manage(Path::new(&from)).map_err(err)?,
            access.check_manage(Path::new(&to)).map_err(err)?,
        )
    };
    if to.exists() {
        return Err(tr!("{name} already exists", name = name_of(&to)));
    }
    std::fs::rename(&from, &to).map_err(err)?;
    Ok(text(&to))
}

#[tauri::command]
fn file_trash(app: State<App>, path: String) -> Res<()> {
    let path = app.access().check_manage(Path::new(&path)).map_err(err)?;
    trash::delete(&path).map_err(err)
}

#[tauri::command]
fn file_reveal(path: String) {
    let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn();
}

#[tauri::command]
fn file_open_external(handle: AppHandle, path: String) -> Res<()> {
    handle.opener().open_path(path, None::<&str>).map_err(err)
}

#[tauri::command]
fn open_url(handle: AppHandle, url: String) -> Res<()> {
    let lower = url.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")) {
        return Err(tr!("Not a web link: {url}", url = url));
    }
    handle.opener().open_url(url, None::<&str>).map_err(err)
}

// ------------------------------------------------------------------ commands: sign

/// Signs a built PDF with the owner's signing service (Settings → Signing: `signUrl`, `signToken`)
/// and writes the signed copy beside the build output (`sign::signed_path`). Returns its path.
#[tauri::command]
async fn sign_pdf(app: State<'_, App>, pdf: String) -> Res<String> {
    let root = app.root().ok_or_else(|| tr!("Open a project folder first."))?;
    let source = app.access().check_manage(Path::new(&pdf)).map_err(err)?;
    let target = sign::signed_path(&root, &source).map_err(err)?;
    let (url, token) = {
        let settings = app.settings();
        let get = |key: &str| settings.value()[key].as_str().unwrap_or("").trim().trim_end_matches('/').to_string();
        (get("signUrl"), get("signToken"))
    };
    if url.is_empty() || token.is_empty() {
        return Err(tr!("Add the signing service and its token in Settings → Signing."));
    }
    let pdf_bytes = std::fs::read(&source).map_err(err)?;
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let boundary = format!(
        "sumi-{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    // reqwest comes with Tauri's updater, which brings rustls without choosing its crypto; install ring as the updater
    // itself does (aws-lc-rs, the non-deprecated choice, would add a C toolchain to the build)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let response = reqwest::Client::new()
        .post(format!("{url}/api/sign"))
        .bearer_auth(&token)
        .header(reqwest::header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
        .body(sign::form(&boundary, &name, &pdf_bytes))
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|e| tr!("Not signed: can't reach {url}: {error}", url = url, error = e))?;
    let status = response.status().as_u16();
    let body = response.bytes().await.map_err(err)?;
    if status != 200 || !body.starts_with(b"%PDF") {
        return Err(sign::refusal(status, &String::from_utf8_lossy(&body)));
    }
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    std::fs::write(&target, &body).map_err(err)?;
    Ok(text(&target))
}

// ------------------------------------------------------------------ commands: build

#[derive(Serialize)]
struct BuildResult {
    code: i32,
    ms: u64,
}

/// Runs the project's build, streaming its output as `build:log` events. Loose Markdown
/// files build in their own folder.
#[tauri::command]
async fn build_run(handle: AppHandle, app: State<'_, App>, file: Option<String>) -> Res<BuildResult> {
    let file = file.map(PathBuf::from);
    let root = app
        .root()
        .or_else(|| file.as_deref().and_then(Path::parent).map(Path::to_path_buf))
        .ok_or_else(|| tr!("Open a folder or a Markdown file first."))?;
    {
        let mut pid = app.build_pid.lock().unwrap_or_else(|e| e.into_inner());
        if pid.is_some() {
            return Err(tr!("A build is already running"));
        }
        *pid = Some(0);
    }
    let result = run_build(&handle, &app, &root, file.as_deref()).await;
    *app.build_pid.lock().unwrap_or_else(|e| e.into_inner()) = None;
    result
}

async fn run_build(handle: &AppHandle, app: &App, root: &Path, file: Option<&Path>) -> Res<BuildResult> {
    let info = detect(app, root);
    let plan = pipeline::plan(&info, file).ok_or_else(|| tr!("Nothing to build: open a Markdown file or configure a build command."))?;
    if let Some(dir) = &plan.create_dir {
        std::fs::create_dir_all(dir).map_err(err)?;
    }
    let log = |line: String| {
        let _ = handle.emit("build:log", line);
    };
    log(format!("$ {}\n", plan.invocation.display()));
    let mut cmd = match &plan.invocation {
        Invocation::Direct { program, args } => {
            let mut c = quiet(program);
            c.args(args);
            c
        }
        Invocation::Shell { command } => {
            let mut c = quiet("cmd.exe");
            c.raw_arg(format!("/d /s /c \"{command}\""));
            c
        }
    };
    cmd.current_dir(root).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let started = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            log(format!("\n{e}\n"));
            return Ok(BuildResult {
                code: -1,
                ms: started.elapsed().as_millis() as u64,
            });
        }
    };
    *app.build_pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
    let streams: Vec<Box<dyn Read + Send>> = [
        child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
        child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    let readers: Vec<_> = streams
        .into_iter()
        .map(|mut stream| {
            let handle = handle.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 8192];
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let _ = handle.emit("build:log", String::from_utf8_lossy(&buf[..n]).into_owned());
                }
            })
        })
        .collect();
    let status = tauri::async_runtime::spawn_blocking(move || {
        let status = child.wait();
        for r in readers {
            let _ = r.join();
        }
        status
    })
    .await
    .map_err(err)?;
    Ok(BuildResult {
        code: status.ok().and_then(|s| s.code()).unwrap_or(-1),
        ms: started.elapsed().as_millis() as u64,
    })
}

#[tauri::command]
fn build_cancel(app: State<App>) {
    if let Some(pid) = *app.build_pid.lock().unwrap_or_else(|e| e.into_inner()) {
        if pid != 0 {
            let _ = quiet("taskkill").args(["/pid", &pid.to_string(), "/T", "/F"]).spawn();
        }
    }
}

// ------------------------------------------------------------------ commands: Claude panel

/// The first match of `where <name>`, preferring an .exe.
fn find_program(name: &str) -> Option<String> {
    let out = quiet("where").arg(name).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines
        .iter()
        .find(|l| l.to_lowercase().ends_with(".exe"))
        .or(lines.first())
        .map(|l| l.to_string())
}

/// Starts Claude Code in the open folder; a running session ends first.
#[tauri::command]
fn claude_start(handle: AppHandle, app: State<App>, id: u32, cols: u16, rows: u16) -> Res<()> {
    let root = app.root().ok_or_else(|| tr!("Open a folder first: Claude starts in the project folder."))?;
    let program = find_program("claude").ok_or_else(|| tr!("Claude Code is not installed: `claude` was not found on PATH."))?;
    let mut slot = app.claude();
    *slot = None;
    *slot = Some(claude::start(&handle, id, &root, &program, cols, rows)?);
    Ok(())
}

#[tauri::command]
fn claude_write(app: State<App>, data: String) -> Res<()> {
    match app.claude().as_mut() {
        Some(s) => s.write(&data).map_err(err),
        None => Ok(()),
    }
}

#[tauri::command]
fn claude_resize(app: State<App>, cols: u16, rows: u16) -> Res<()> {
    app.claude().as_ref().map_or(Ok(()), |s| s.resize(cols, rows))
}

#[tauri::command]
fn claude_stop(app: State<App>) {
    *app.claude() = None;
}

// ------------------------------------------------------------------ window

fn create_window(handle: &AppHandle) -> tauri::Result<WebviewWindow> {
    let app = handle.state::<App>();
    let (bounds, theme) = {
        let s = app.settings();
        (s.bounds(), s.str("theme").map(String::from))
    };
    let dark = theme.as_deref() == Some("dark");
    let opener = handle.clone();
    let mut builder = WebviewWindowBuilder::new(handle, MAIN, WebviewUrl::App("index.html".into()))
        .title("Sumi")
        .min_inner_size(720.0, 480.0)
        .decorations(false)
        .visible(false)
        .zoom_hotkeys_enabled(true)
        .theme(theme_of(theme.as_deref()))
        .background_color(if dark { Color(0x1e, 0x1f, 0x22, 0xff) } else { Color(0xff, 0xff, 0xff, 0xff) })
        // Links never navigate the window away; web links open in the browser.
        .on_navigation(move |url| {
            if url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost") {
                return true;
            }
            if matches!(url.scheme(), "http" | "https" | "mailto") {
                let _ = opener.opener().open_url(url.as_str(), None::<&str>);
            }
            false
        });
    builder = match bounds {
        Some((x, y, w, h)) if on_screen(handle, x, y, w) => builder.inner_size(w, h).position(x, y),
        Some((_, _, w, h)) => builder.inner_size(w, h).center(),
        None => builder.inner_size(1360.0, 860.0).center(),
    };
    let window = builder.build()?;
    let w = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { .. } = event {
            save_bounds(&w);
        }
    });
    Ok(window)
}

/// Whether a saved position still lies on a connected monitor.
fn on_screen(handle: &AppHandle, x: f64, y: f64, width: f64) -> bool {
    handle.available_monitors().unwrap_or_default().iter().any(|m| {
        let scale = m.scale_factor();
        let (pos, size) = (m.position().to_logical::<f64>(scale), m.size().to_logical::<f64>(scale));
        x < pos.x + size.width - 100.0 && x + width > pos.x + 100.0 && y >= pos.y - 10.0 && y < pos.y + size.height - 100.0
    })
}

fn save_bounds(window: &WebviewWindow) {
    if window.is_maximized().unwrap_or(false) || window.is_minimized().unwrap_or(false) || window.is_fullscreen().unwrap_or(false) {
        return;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    let (pos, size) = (pos.to_logical::<f64>(scale), size.to_logical::<f64>(scale));
    let app = window.state::<App>();
    let mut s = app.settings();
    s.set_bounds(pos.x, pos.y, size.width, size.height);
    s.save();
}

pub fn run() {
    suite_i18n::follow_windows(include_str!("../../de.json"));
    refresh_path();
    tauri::Builder::default()
        // A second launch (double-clicking another file) hands its paths to this window.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            let paths: Vec<String> = target::from_args(&argv, Path::new(&cwd)).iter().map(|p| text(p)).collect();
            if let Some(w) = app.get_webview_window(MAIN) {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            if !paths.is_empty() {
                let _ = app.emit("open-paths", paths);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(suite_updater::init())
        .setup(|app| {
            let config = app.path().app_config_dir()?;
            let legacy = app.path().data_dir().ok().map(|d| d.join("Pandown").join("settings.json"));
            app.manage(App {
                access: Mutex::new(Access::default()),
                watcher: Mutex::new(None),
                build_pid: Mutex::new(None),
                settings: Mutex::new(Settings::load(&config, legacy)),
                claude: Mutex::new(None),
            });
            create_window(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            settings_get,
            settings_set,
            project_set_build_command,
            pick_folder,
            pick_project,
            pick_markdown,
            new_project,
            classify,
            open_folder,
            open_markdown,
            initial_paths,
            folder_tree,
            folder_project,
            session_save,
            file_read,
            file_write,
            file_create,
            file_rename,
            file_trash,
            file_reveal,
            file_open_external,
            open_url,
            build_run,
            build_cancel,
            sign_pdf,
            claude_start,
            claude_write,
            claude_resize,
            claude_stop,
        ])
        .run(tauri::generate_context!())
        .expect("Sumi failed to start");
}
