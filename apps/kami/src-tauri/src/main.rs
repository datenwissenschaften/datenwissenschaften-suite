// Kami's native side: windows, files, dialogs, printing. All PDF work happens in the web view (pdf.js).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod print;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use suite_i18n::tr;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::webview::NewWindowResponse;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, EventTarget, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

const MAX_RECENT: usize = 8;
/// Images the web view shows itself. TIFF is not one of them, so it is converted to PNG here.
const IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "jfif", "pjpeg", "pjp", "gif", "webp", "avif", "bmp", "dib", "ico", "svg", "tif", "tiff",
];

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}
fn is_pdf(p: &Path) -> bool {
    ext_of(p) == "pdf"
}
fn is_image(p: &Path) -> bool {
    IMAGE_EXTS.contains(&ext_of(p).as_str())
}
fn same_file(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

// ---------------------------------------------------------------- state (window size, recent files, theme)

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    #[serde(default)]
    recent: Vec<String>,
    bounds: Option<Bounds>,
    dark: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct AppState {
    state_file: PathBuf,
    saved: Mutex<()>,
    /// Window label -> the file it shows (None: start screen).
    windows: Mutex<HashMap<String, Option<PathBuf>>>,
    /// Window label -> the page to show once its file has loaded (`--page=N`, from Tomo's search).
    pages: Mutex<HashMap<String, u32>>,
    next_id: Mutex<u32>,
}

fn load_saved(app: &AppHandle) -> Saved {
    let st = app.state::<AppState>();
    fs::read_to_string(&st.state_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn update_saved(app: &AppHandle, f: impl FnOnce(&mut Saved)) {
    let st = app.state::<AppState>();
    let _guard = st.saved.lock().unwrap();
    let mut saved = load_saved(app);
    f(&mut saved);
    if let Ok(json) = serde_json::to_string_pretty(&saved) {
        let _ = fs::write(&st.state_file, json);
    }
}

fn add_recent(app: &AppHandle, file: &Path) {
    let file = file.to_string_lossy().into_owned();
    update_saved(app, |s| {
        s.recent.retain(|f| !f.eq_ignore_ascii_case(&file));
        s.recent.insert(0, file.clone());
        s.recent.truncate(MAX_RECENT);
    });
}

// ---------------------------------------------------------------- windows

fn file_from_args(argv: &[String], cwd: &Path) -> Option<PathBuf> {
    argv.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| cwd.join(a))
        .find(|p| (is_pdf(p) || is_image(p)) && p.is_file())
}

/// `--page=N` on the command line: the page to open the PDF at.
fn page_from_args(argv: &[String]) -> Option<u32> {
    argv.iter().find_map(|a| a.strip_prefix("--page=")?.parse().ok()).filter(|&n| n > 0)
}

/// The saved position, if it is still on a connected screen.
fn window_bounds(app: &AppHandle) -> (f64, f64, Option<(f64, f64)>) {
    let Some(b) = load_saved(app).bounds else { return (1080.0, 1200.0, None) };
    let visible = app.available_monitors().unwrap_or_default().iter().any(|m| {
        let s = m.scale_factor();
        let wa = m.work_area();
        let (x, y) = (wa.position.x as f64 / s, wa.position.y as f64 / s);
        let (w, h) = (wa.size.width as f64 / s, wa.size.height as f64 / s);
        b.x < x + w - 100.0 && b.x + b.width > x + 100.0 && b.y >= y - 10.0 && b.y < y + h - 100.0
    });
    (b.width, b.height, visible.then_some((b.x, b.y)))
}

fn save_bounds(app: &AppHandle, win: &tauri::Window) {
    if win.is_maximized().unwrap_or(false) || win.is_minimized().unwrap_or(false) || win.is_fullscreen().unwrap_or(false) {
        return;
    }
    let s = win.scale_factor().unwrap_or(1.0);
    if let (Ok(pos), Ok(size)) = (win.outer_position(), win.inner_size()) {
        let (pos, size) = (pos.to_logical::<f64>(s), size.to_logical::<f64>(s));
        update_saved(app, |saved| {
            saved.bounds = Some(Bounds {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            })
        });
    }
}

fn theme_color(dark: bool) -> Color {
    if dark {
        Color(0x18, 0x18, 0x1a, 255)
    } else {
        Color(0xfb, 0xfa, 0xf8, 255)
    }
}

fn create_window(app: &AppHandle, file: Option<PathBuf>, page: Option<u32>) -> tauri::Result<()> {
    let st = app.state::<AppState>();
    let label = {
        let mut id = st.next_id.lock().unwrap();
        *id += 1;
        format!("w{id}")
    };
    st.windows.lock().unwrap().insert(label.clone(), file);
    if let Some(page) = page {
        st.pages.lock().unwrap().insert(label.clone(), page);
    }

    let (width, height, pos) = window_bounds(app);
    let offset = app.webview_windows().len() as f64 * 28.0;
    let dark = load_saved(app).dark.unwrap_or(false);
    let opener = app.clone();
    let mut builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("Kami")
        .inner_size(width, height)
        .min_inner_size(520.0, 400.0)
        .decorations(false)
        .visible(false) // the page shows the window once it has painted
        .background_color(theme_color(dark))
        .browser_accelerator_keys(false) // no reload, browser print or find: the page has its own keys
        .on_navigation(|url| url.host_str() == Some("tauri.localhost") || url.scheme() == "tauri")
        .on_new_window(move |url, _| {
            if matches!(url.scheme(), "http" | "https" | "mailto") {
                let _ = opener.opener().open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        });
    builder = match pos {
        Some((x, y)) => builder.position(x + offset, y + offset),
        None => builder.center(),
    };
    let win = builder.build()?;

    let handle = app.clone();
    let w = win.as_ref().window();
    win.on_window_event(move |e| match e {
        WindowEvent::CloseRequested { .. } => save_bounds(&handle, &w),
        WindowEvent::Destroyed => {
            handle.state::<AppState>().windows.lock().unwrap().remove(w.label());
        }
        _ => {}
    });
    Ok(())
}

/// Focuses the window that already shows `file` (at `page`, if given), lets an empty `from` window take it,
/// or opens a new window.
fn open_file(app: &AppHandle, file: PathBuf, from: Option<&str>, page: Option<u32>) {
    let file = std::path::absolute(&file).unwrap_or(file);
    let st = app.state::<AppState>();
    let mut windows = st.windows.lock().unwrap();
    let existing = windows
        .iter()
        .find(|(_, f)| f.as_deref().is_some_and(|f| same_file(f, &file)))
        .map(|(l, _)| l.clone());
    if let Some(label) = existing {
        drop(windows);
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.unminimize();
            let _ = w.set_focus();
            if let Some(page) = page {
                let _ = app.emit_to(EventTarget::webview_window(&label), "page", page);
            }
        }
        return;
    }
    if let Some(label) = from {
        if let Some(slot @ None) = windows.get_mut(label) {
            *slot = Some(file.clone());
            drop(windows);
            let _ = app.emit_to(EventTarget::webview_window(label), "open", file.to_string_lossy());
            return;
        }
    }
    drop(windows);
    let _ = create_window(app, Some(file), page);
}

fn set_window_file(app: &AppHandle, label: &str, file: Option<PathBuf>) {
    if let Some(slot) = app.state::<AppState>().windows.lock().unwrap().get_mut(label) {
        *slot = file;
    }
}

/// Windows jump list ("Recent" in the taskbar menu).
fn add_to_shell_recent(file: &Path) {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        windows::Win32::UI::Shell::SHAddToRecentDocs(windows::Win32::UI::Shell::SHARD_PATHW.0 as u32, Some(wide.as_ptr().cast()));
    }
}

// ---------------------------------------------------------------- commands

#[tauri::command]
fn initial_file(window: WebviewWindow, state: tauri::State<AppState>) -> Option<String> {
    state
        .windows
        .lock()
        .unwrap()
        .get(window.label())
        .cloned()
        .flatten()
        .map(|f| f.to_string_lossy().into_owned())
}

/// The page to open the window's file at, once.
#[tauri::command]
fn initial_page(window: WebviewWindow, state: tauri::State<AppState>) -> Option<u32> {
    state.pages.lock().unwrap().remove(window.label())
}

#[tauri::command]
fn set_file(app: AppHandle, window: WebviewWindow, path: Option<String>) {
    set_window_file(&app, window.label(), path.map(PathBuf::from));
}

#[tauri::command]
async fn open_dialog(app: AppHandle, window: WebviewWindow) {
    let all: Vec<&str> = std::iter::once("pdf").chain(IMAGE_EXTS.iter().copied()).collect();
    let picked = app
        .dialog()
        .file()
        .set_parent(&window)
        .add_filter(tr!("PDFs and images"), &all)
        .add_filter(tr!("PDF documents"), &["pdf"])
        .add_filter(tr!("Images"), IMAGE_EXTS)
        .add_filter(tr!("All files"), &["*"])
        .blocking_pick_files();
    for f in picked.unwrap_or_default() {
        if let Ok(p) = f.into_path() {
            open_file(&app, p, Some(window.label()), None);
        }
    }
}

/// async: a sync command runs on the main thread, where building a new window hangs (see main()).
#[tauri::command]
async fn open_path(app: AppHandle, window: WebviewWindow, path: String) {
    let p = PathBuf::from(path);
    if p.is_file() {
        open_file(&app, p, Some(window.label()), None);
    }
}

#[tauri::command]
async fn read_file(app: AppHandle, window: WebviewWindow, path: String) -> Result<Response, String> {
    let p = PathBuf::from(&path);
    let mut data = fs::read(&p).map_err(|e| e.to_string())?;
    if matches!(ext_of(&p).as_str(), "tif" | "tiff") {
        let img = image::load_from_memory_with_format(&data, image::ImageFormat::Tiff).map_err(|e| e.to_string())?;
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        data = png;
    }
    set_window_file(&app, window.label(), Some(p.clone()));
    if is_pdf(&p) {
        add_recent(&app, &p);
    }
    add_to_shell_recent(&p);
    Ok(Response::new(data))
}

/// Body: the PDF bytes. Header `path`: the target, percent-encoded.
#[tauri::command]
async fn save_file(app: AppHandle, window: WebviewWindow, request: Request<'_>) -> Result<String, String> {
    let path = request
        .headers()
        .get("path")
        .and_then(|v| v.to_str().ok())
        .map(|s| percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned())
        .ok_or("No target path")?;
    let InvokeBody::Raw(data) = request.body() else {
        return Err("Expected the PDF bytes".into());
    };
    // Write next to the target, then swap, so a failed save never leaves a half-written PDF.
    let tmp = format!("{path}.dwreader-{}.tmp", std::process::id());
    fs::write(&tmp, data).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    let p = PathBuf::from(&path);
    set_window_file(&app, window.label(), Some(p.clone()));
    add_recent(&app, &p);
    Ok(path)
}

#[tauri::command]
async fn save_dialog(app: AppHandle, window: WebviewWindow, default_path: Option<String>) -> Option<String> {
    let mut dlg = app.dialog().file().set_parent(&window).add_filter(tr!("PDF documents"), &["pdf"]);
    if let Some(p) = default_path.map(PathBuf::from) {
        if let Some(dir) = p.parent() {
            dlg = dlg.set_directory(dir);
        }
        if let Some(name) = p.file_name() {
            dlg = dlg.set_file_name(name.to_string_lossy());
        }
    }
    dlg.blocking_save_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn recent(app: AppHandle) -> Vec<String> {
    load_saved(&app).recent.into_iter().filter(|f| Path::new(f).is_file()).collect()
}

/// The images next to `path`, in Explorer's order.
#[tauri::command]
async fn list_images(path: String) -> Vec<String> {
    let Some(dir) = Path::new(&path).parent() else { return vec![] };
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| is_image(p) && p.is_file()).collect())
        .unwrap_or_default();
    files.sort_by(|a, b| explorer_order(a, b));
    files.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

fn explorer_order(a: &Path, b: &Path) -> std::cmp::Ordering {
    let name = |p: &Path| windows::core::HSTRING::from(p.file_name().unwrap_or_default());
    unsafe { windows::Win32::UI::Shell::StrCmpLogicalW(&name(a), &name(b)).cmp(&0) }
}

#[tauri::command]
fn set_theme(app: AppHandle, window: WebviewWindow, dark: bool) {
    let _ = window.set_background_color(Some(theme_color(dark)));
    if load_saved(&app).dark != Some(dark) {
        update_saved(&app, |s| s.dark = Some(dark));
    }
}

#[tauri::command]
fn devtools(window: WebviewWindow) {
    if window.is_devtools_open() {
        window.close_devtools()
    } else {
        window.open_devtools()
    }
}

#[tauri::command]
async fn printers() -> Vec<print::Printer> {
    print::printers()
}

#[tauri::command]
async fn print(window: WebviewWindow, opts: print::PrintOpts) -> print::PrintResult {
    print::print(&window, opts).await
}

// ---------------------------------------------------------------- app

fn main() {
    suite_i18n::follow_windows(include_str!("../../de.json"));
    tauri::Builder::default()
        // One process for all windows: a second launch (double-clicking another file) hands its
        // file to this process, which opens it in a new window. The plugin calls this inside a window
        // message; building a window right there hangs the app for good when it lands while another
        // window is still being built (a second launch during startup). From a thread, Tauri queues it.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            let app = app.clone();
            std::thread::spawn(move || match file_from_args(&argv, Path::new(&cwd)) {
                Some(f) => open_file(&app, f, None, page_from_args(&argv)),
                None => {
                    let _ = create_window(&app, None, None);
                }
            });
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(suite_updater::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            fs::create_dir_all(&dir)?;
            app.manage(AppState {
                state_file: dir.join("state.json"),
                saved: Mutex::new(()),
                windows: Mutex::new(HashMap::new()),
                pages: Mutex::new(HashMap::new()),
                next_id: Mutex::new(0),
            });
            let argv: Vec<String> = std::env::args().collect();
            let cwd = std::env::current_dir()?;
            create_window(app.handle(), file_from_args(&argv, &cwd), page_from_args(&argv))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initial_file,
            initial_page,
            set_file,
            open_dialog,
            open_path,
            read_file,
            save_file,
            save_dialog,
            recent,
            list_images,
            set_theme,
            devtools,
            printers,
            print
        ])
        .run(tauri::generate_context!())
        .expect("Kami failed to start");
}
