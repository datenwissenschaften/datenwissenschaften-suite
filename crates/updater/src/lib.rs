//! Quiet updates shared by the suite's apps, on one of three paths (see
//! `docs/machine-install-implementation-plan.md`):
//!
//! - **Per-user copy** (`%LOCALAPPDATA%\<App>`): at start the app looks for a newer signed release (endpoint and
//!   public key in the app's `tauri.conf.json` under `plugins.updater`) and downloads it in the background. The
//!   installer only runs once the app exits, after every window has closed through its own unsaved-changes check,
//!   so an update never interrupts work.
//! - **Machine copy** (`%ProgramFiles%\<App>`): the app can't write there, so it installs nothing itself. On exit
//!   it starts the SYSTEM task (`suite-machine-update`), which installs a newer release once the app is closed.
//!   At start it removes a leftover per-user copy of itself that isn't running.
//! - **Per-user copy beside a machine copy**: no update; it uninstalls itself on exit (settings stay).
//!
//! Debug builds never update, so `tauri dev` can't replace the installed app.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use suite_machine_update::{in_use, TASK};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, RunEvent, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A downloaded, signature-checked update waiting for the app to exit.
#[derive(Default)]
struct Pending(Mutex<Option<(Update, Vec<u8>)>>);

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
            if cfg!(debug_assertions) {
                return Ok(());
            }
            let product = app.package_info().name.clone();
            let kind = kind_of(&product);
            app.manage(kind);
            match kind {
                Kind::Machine => drop(std::thread::spawn(move || remove_user_copy(&product))),
                Kind::UserBesideMachine => {}
                Kind::User => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) = download(&app).await {
                            eprintln!("update check failed: {e}");
                        }
                    });
                }
            }
            Ok(())
        })
        .on_event(|app, event| {
            if matches!(event, RunEvent::Exit) {
                match app.try_state::<Kind>().map(|c| *c) {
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

// shortcut: checks once per start; a long-running instance only updates after a restart.
async fn download<R: Runtime>(app: &AppHandle<R>) -> tauri_plugin_updater::Result<()> {
    // The user closed the app, so it stays closed after the install. `/CurrentUser`: the installer can install
    // for all users too, and a per-user copy stays per user.
    let updater = app.updater_builder().restart_after_install(false).installer_arg("/CurrentUser").build()?;
    let Some(update) = updater.check().await? else {
        return Ok(());
    };
    let bytes = update.download(|_, _| {}, || {}).await?;
    *app.state::<Pending>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some((update, bytes));
    Ok(())
}

/// Runs the downloaded installer (quietly, see `plugins.updater.windows.installMode`); it replaces the
/// app while this process ends. A failed install keeps the current version and tries again next start.
fn install<R: Runtime>(app: &AppHandle<R>) {
    let pending = app.state::<Pending>().0.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((update, bytes)) = pending {
        if let Err(e) = update.install(bytes) {
            eprintln!("update install failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
