//! `suite-update.exe`: run by the SYSTEM task `\Datenwissenschaften\Suite Update` with no arguments. Tomo's
//! installer calls it with `--register` / `--unregister`. It lives in Tomo's install folder under Program Files
//! (admins only), which also holds its downloads and its log.

#![windows_subsystem = "windows"]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use suite_machine_update::{in_use, manifest_url, offer, suite_apps, task_xml, verify, INSTALL_ARGS, PUBKEY, TASK};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn main() {
    let me = std::env::current_exe().expect("own path");
    let dir = me.parent().expect("own folder").to_path_buf();
    let result = match std::env::args().nth(1).as_deref() {
        None => run(&dir, &me),
        Some("--register") => register(&dir, &me),
        Some("--unregister") => schtasks(&["/Delete", "/F", "/TN", TASK]),
        Some(other) => Err(format!("unknown argument {other}")),
    };
    if let Err(e) = result {
        log(&dir, &e);
        std::process::exit(1);
    }
}

fn run(dir: &Path, me: &Path) -> Result<(), String> {
    let old = me.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let http = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?;
    let uninstall = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(UNINSTALL).map_err(|e| e.to_string())?;
    // Only what is installed for all users: a per-user copy updates itself.
    let publisher = |name: &String| uninstall.open_subkey(name).and_then(|key| key.get_value("Publisher")).unwrap_or_default();
    let installed = uninstall.enum_keys().flatten().map(|name| (name.clone(), publisher(&name)));
    for app in suite_apps(installed) {
        let Ok(key) = uninstall.open_subkey(&app) else { continue };
        if let Err(e) = update(&app, &key, &http, dir, me, &old) {
            log(dir, &format!("{app}: {e}"));
        }
    }
    Ok(())
}

fn update(app: &str, key: &RegKey, http: &reqwest::blocking::Client, dir: &Path, me: &Path, old: &Path) -> Result<(), String> {
    let value = |name: &str| key.get_value::<String, _>(name).map_err(|e| format!("{name}: {e}"));
    let installed = value("DisplayVersion")?;
    let exe = PathBuf::from(value("InstallLocation")?.trim_matches('"')).join(value("MainBinaryName")?);
    let get = |url: &str| http.get(url).send().and_then(|r| r.error_for_status()).map_err(|e| e.to_string());
    let manifest = get(&manifest_url(app))?.text().map_err(|e| e.to_string())?;
    let Some(offer) = offer(&installed, &manifest)? else { return Ok(()) };
    if !free(&exe) {
        return Err(format!("{} waits: the app is running", offer.version));
    }
    let bytes = get(&offer.url)?.bytes().map_err(|e| e.to_string())?;
    verify(app, &offer, &bytes, PUBKEY)?;
    // Exactly the verified bytes, in a folder only admins can write to.
    let updates = dir.join("updates");
    std::fs::create_dir_all(&updates).map_err(|e| e.to_string())?;
    let setup = updates.join(format!("{app}-setup.exe"));
    std::fs::write(&setup, &bytes).map_err(|e| e.to_string())?;
    if !free(&exe) {
        let _ = std::fs::remove_file(&setup);
        return Err(format!("{} waits: the app was started", offer.version));
    }
    // Tomo's installer replaces this exe; a running exe can be renamed, not overwritten.
    let _ = std::fs::rename(me, old);
    let status = Command::new(&setup).args(INSTALL_ARGS).env("TEMP", &updates).env("TMP", &updates).status();
    if !me.exists() {
        let _ = std::fs::rename(old, me);
    }
    let _ = std::fs::remove_file(&setup);
    match status {
        Ok(s) if s.success() => {
            log(dir, &format!("{app}: {installed} -> {}", offer.version));
            Ok(())
        }
        Ok(s) => Err(format!("installer for {} failed ({s})", offer.version)),
        Err(e) => Err(format!("installer for {} did not start: {e}", offer.version)),
    }
}

/// Waits up to 30 s for the app to close: it starts the task while it exits.
fn free(exe: &Path) -> bool {
    for _ in 0..30 {
        if !in_use(exe) {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

fn register(dir: &Path, me: &Path) -> Result<(), String> {
    // schtasks reads the XML as UTF-16 with a byte-order mark, as its encoding attribute says.
    let xml: Vec<u8> = std::iter::once(0xFEFF).chain(task_xml(me).encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let file = dir.join("suite-update-task.xml");
    std::fs::write(&file, xml).map_err(|e| e.to_string())?;
    let result = schtasks(&["/Create", "/F", "/TN", TASK, "/XML", &file.display().to_string()]);
    let _ = std::fs::remove_file(&file);
    result
}

fn schtasks(args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let out = Command::new("schtasks.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("schtasks {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn log(dir: &Path, msg: &str) {
    let path = dir.join("suite-update.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {msg}", humantime::format_rfc3339_seconds(SystemTime::now()));
    }
}
