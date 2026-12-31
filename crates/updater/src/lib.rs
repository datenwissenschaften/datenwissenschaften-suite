//! Quiet updates shared by the suite's apps, on one of three paths (see
//! `docs/machine-install-implementation-plan.md`):
//!
//! - **Per-user copy** (`%LOCALAPPDATA%\<App>`): at start and every 4 hours the app looks for a newer signed release (endpoint and
//!   public key in the app's `tauri.conf.json` under `plugins.updater`) and downloads it in the background. The
//!   installer only runs once the app exits, after every window has closed through its own unsaved-changes check,
//!   so an update never interrupts work.
//! - **Machine copy** (`%ProgramFiles%\<App>`): the app can't write there, so it installs nothing itself. On exit
//!   it starts the SYSTEM task (`suite-machine-update`), which installs a newer release once the app is closed.
//!   A tray app would never exit: with no window open and nobody at the computer it closes for the update by itself
//!   and is opened again (`reopen.ps1`). At start it removes a leftover per-user copy of itself that isn't running.
//! - **Per-user copy beside a machine copy**: no update; it uninstalls itself on exit (settings stay).
//!
//! Work that must not be cut off keeps the app open with [`hold`]. An app that stays open shows the waiting version ([`waiting`], announced by the event [`READY`]) and can
//! restart into it ([`restart`]).
//!
//! Debug builds never update, so `tauri dev` can't replace the installed app.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use suite_machine_update::{in_use, TASK};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Windows reads it when a program starts: `RunAsInvoker` means "with the rights of whoever starts it".
const COMPAT_LAYER: &str = "__COMPAT_LAYER";

/// Emitted once a newer version is ready.
pub const READY: &str = "suite-update-ready";
/// As often as the SYSTEM task looks.
const CHECK_EVERY: Duration = Duration::from_secs(4 * 60 * 60);

/// How often a tray app looks whether it can close for a waiting version.
const LOOK_EVERY: Duration = Duration::from_secs(5 * 60);
/// Nobody has touched the computer for this long: nobody misses a tray app for a minute.
const AWAY: Duration = Duration::from_secs(10 * 60);
/// The version the app last closed for by itself. An install that failed must not close it again and again.
const TRIED: &str = "SUITE_TRIED";
static HOLDS: AtomicUsize = AtomicUsize::new(0);

/// Keeps the app from closing by itself until dropped.
pub struct Hold(());

pub fn hold() -> Hold {
    HOLDS.fetch_add(1, Ordering::SeqCst);
    Hold(())
}

impl Drop for Hold {
    fn drop(&mut self) {
        HOLDS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// An update waiting for the app to exit: per user with its downloaded, signature-checked installer, for all
/// users without one.
#[derive(Default)]
struct Pending {
    update: Mutex<Option<(Update, Option<Vec<u8>>)>>,
    restart: AtomicBool,
    /// Closed by itself, so it comes back without a window.
    quiet: AtomicBool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Machine,
    UserBesideMachine,
    User,
}

/// The plugin to register on each app's builder, after Tauri's own updater plugin (which reads the
/// config): `.plugin(tauri_plugin_updater::Builder::new().build()).plugin(suite_updater::init())`.
/// Registering that plugin from in here instead deadlocks the app at start.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("suite-updater")
        .setup(|app, _| {
            app.manage(Pending::default());
            // Left over when an update restarted the app; what the app starts must not inherit it.
            std::env::remove_var(COMPAT_LAYER);
            let tried = std::env::var(TRIED).ok();
            std::env::remove_var(TRIED);
            if cfg!(debug_assertions) {
                return Ok(());
            }
            let product = app.package_info().name.clone();
            let kind = kind_of(&product);
            app.manage(kind);
            match kind {
                Kind::Machine => {
                    std::thread::spawn(move || remove_user_copy(&product));
                    keep_checking(app.clone(), false);
                    close_when_away(app.clone(), tried);
                }
                Kind::UserBesideMachine => {}
                Kind::User => keep_checking(app.clone(), true),
            }
            Ok(())
        })
        .on_event(|app, event| {
            if matches!(event, RunEvent::Exit) {
                match app.try_state::<Kind>().map(|c| *c) {
                    Some(Kind::Machine) if app.state::<Pending>().restart.load(Ordering::Relaxed) => reopen(app),
                    Some(Kind::Machine) => start(Path::new("schtasks.exe"), &["/Run", "/TN", TASK]),
                    Some(Kind::UserBesideMachine) => {
                        if let Some(dir) = own_dir() {
                            start(&dir.join("uninstall.exe"), &["/S", "/CurrentUser"]);
                        }
                    }
                    _ => install(app),
                }
            }
        })
        .build()
}

fn own_dir() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_path_buf())
}

fn program_files() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into()))
}

fn under_program_files(path: &Path) -> bool {
    let (path, root) = (path.display().to_string().to_lowercase(), program_files().display().to_string().to_lowercase());
    path.starts_with(&format!("{}\\", root.trim_end_matches('\\')))
}

fn kind_of(product: &str) -> Kind {
    let Ok(exe) = std::env::current_exe() else { return Kind::User };
    if under_program_files(&exe) {
        Kind::Machine
    } else if exe.file_name().is_some_and(|name| program_files().join(product).join(name).exists()) {
        Kind::UserBesideMachine
    } else {
        Kind::User
    }
}

/// Removes the per-user install registered in HKCU, unless it is running: then it removes itself on exit.
fn remove_user_copy(product: &str) {
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{product}");
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(key) else {
        return;
    };
    let (Ok(location), Ok(binary)) = (key.get_value::<String, _>("InstallLocation"), key.get_value::<String, _>("MainBinaryName")) else {
        return;
    };
    let dir = PathBuf::from(location.trim_matches('"'));
    if !under_program_files(&dir) && !in_use(&dir.join(binary)) {
        // The uninstaller keeps the settings in %APPDATA% (only /DELETEAPPDATA removes them).
        start(&dir.join("uninstall.exe"), &["/S", "/CurrentUser"]);
    }
}

fn start(program: &Path, args: &[&str]) {
    if let Err(e) = Command::new(program).args(args).creation_flags(CREATE_NO_WINDOW).spawn() {
        eprintln!("{} failed to start: {e}", program.display());
    }
}

fn keep_checking<R: Runtime>(app: AppHandle<R>, installs: bool) {
    std::thread::spawn(move || loop {
        if let Err(e) = tauri::async_runtime::block_on(check(&app, installs)) {
            eprintln!("update check failed: {e}");
        }
        std::thread::sleep(CHECK_EVERY);
    });
}

/// Closes a tray app for the waiting version once nobody would notice, and opens it again.
fn close_when_away<R: Runtime>(app: AppHandle<R>, tried: Option<String>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(LOOK_EVERY);
        let Some(version) = waiting(&app) else { continue };
        let open = app.webview_windows().values().any(|w| w.is_visible().unwrap_or(true));
        if may_close(open, HOLDS.load(Ordering::SeqCst), away(), tried.as_deref() == Some(&version)) {
            app.state::<Pending>().quiet.store(true, Ordering::Relaxed);
            restart(&app);
            return;
        }
    });
}

fn may_close(open: bool, holds: usize, away: Duration, tried: bool) -> bool {
    !open && holds == 0 && away >= AWAY && !tried
}

/// How long nobody has touched the keyboard or the mouse.
fn away() -> Duration {
    let mut last = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `last` is a valid struct with its size set.
    if !unsafe { GetLastInputInfo(&mut last) }.as_bool() {
        return Duration::ZERO;
    }
    let now = unsafe { GetTickCount() };
    Duration::from_millis(now.wrapping_sub(last.dwTime).into())
}

/// Leaves a helper behind that has the task install the update and opens the app again.
fn reopen<R: Runtime>(app: &AppHandle<R>) {
    let Ok(exe) = std::env::current_exe() else { return };
    let pending = app.state::<Pending>();
    let quiet = pending.quiet.load(Ordering::Relaxed);
    let info = app.package_info();
    let mut helper = Command::new("powershell.exe");
    helper.args(["-NoProfile", "-NonInteractive", "-Command", include_str!("reopen.ps1")]);
    helper
        .env("SUITE_TASK", TASK)
        .env("SUITE_APP", &info.name)
        .env("SUITE_OLD", info.version.to_string());
    helper.env("SUITE_EXE", exe).env("SUITE_HIDDEN", if quiet { "1" } else { "" });
    helper.env(TRIED, waiting(app).unwrap_or_default());
    if let Err(e) = helper.creation_flags(CREATE_NO_WINDOW).spawn() {
        eprintln!("the app can't be opened again: {e}");
        start(Path::new("schtasks.exe"), &["/Run", "/TN", TASK]);
    }
}

/// Looks for a newer release and, where this copy `installs` it itself, downloads it.
async fn check<R: Runtime>(app: &AppHandle<R>, installs: bool) -> tauri_plugin_updater::Result<()> {
    // The user closed the app, so it stays closed after the install. `/CurrentUser`: the installer can install
    // for all users too, and a per-user copy stays per user.
    let updater = app.updater_builder().restart_after_install(false).installer_arg("/CurrentUser").build()?;
    let Some(update) = updater.check().await? else {
        return Ok(());
    };
    if waiting(app).is_some_and(|version| version == update.version) {
        return Ok(());
    }
    let bytes = if installs { Some(update.download(|_, _| {}, || {}).await?) } else { None };
    *lock(app.state::<Pending>().inner()) = Some((update, bytes));
    app.emit(READY, ()).map_err(Into::into)
}

fn lock(pending: &Pending) -> std::sync::MutexGuard<'_, Option<(Update, Option<Vec<u8>>)>> {
    pending.update.lock().unwrap_or_else(|e| e.into_inner())
}

/// The newer version that is ready.
pub fn waiting<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    lock(app.state::<Pending>().inner()).as_ref().map(|(update, _)| update.version.clone())
}

/// Exits the app, installs the waiting version and starts it again.
pub fn restart<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Pending>().restart.store(true, Ordering::Relaxed);
    app.exit(0);
}

/// Runs the downloaded installer (quietly, see `plugins.updater.windows.installMode`); it replaces the
/// app while this process ends. A failed install keeps the current version and tries again next start.
fn install<R: Runtime>(app: &AppHandle<R>) {
    let pending = app.state::<Pending>();
    let update = lock(pending.inner()).take();
    if let Some((update, Some(bytes))) = update {
        let restart = pending.restart.load(Ordering::Relaxed);
        // The installer asks for the highest rights the account can get. That is a UAC prompt even for a standard
        // user in a group such as Network Configuration Operators, and a per-user install needs none of them.
        std::env::set_var(COMPAT_LAYER, "RunAsInvoker");
        if let Err(e) = update.restart_after_install(restart).install(bytes) {
            eprintln!("update install failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tray_app_closes_only_when_nobody_notices() {
        assert!(may_close(false, 0, AWAY, false));
        assert!(!may_close(true, 0, AWAY, false), "a window is open");
        assert!(!may_close(false, 1, AWAY, false), "work is running");
        assert!(!may_close(false, 0, AWAY - Duration::from_secs(1), false), "someone is there");
        assert!(!may_close(false, 0, AWAY, true), "it was tried before");
    }

    #[test]
    fn only_paths_inside_program_files_count_as_machine_copies() {
        let pf = program_files();
        assert!(under_program_files(&pf.join(r"Kami\DatenwissenschaftenKami.exe")));
        assert!(!under_program_files(Path::new(
            r"C:\Users\martin\AppData\Local\Kami\DatenwissenschaftenKami.exe"
        )));
        // A sibling folder that only starts with the same name is not inside.
        assert!(!under_program_files(Path::new(&format!("{} (x86)\\Kami\\k.exe", pf.display()))));
    }
}
