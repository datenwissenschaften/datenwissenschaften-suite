//! Fumi's logins. Vaultwarden holds them; Tomo cannot keep the vault unlocked, so "Load logins from
//! Vaultwarden" copies them once (through `bw`) into Windows Credential Manager, which Fumi reads at run time.
//! Secrets never reach the log, the page or an error message.

use serde::Serialize;
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::process::Command;
use suite_i18n::tr;
use tomo_core::fumi::config::Config;

pub const FASTMAIL: &str = "com.datenwissenschaften.tomo.fumi.fastmail";
pub const ICLOUD: &str = "com.datenwissenschaften.tomo.fumi.icloud";
const SERVICE: &str = "Tomo Fumi";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The account names stored (no secrets), for the Mail tab.
#[derive(Clone, Default, Serialize)]
pub struct Stored {
    pub fastmail: Option<String>,
    pub icloud: Option<String>,
}

fn entry(target: &str, user: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new_with_target(target, SERVICE, user).map_err(|e| tr!("Credential Manager: {error}", error = e))
}

/// The account name and secret stored under `target`.
pub fn read(target: &str) -> Option<(String, String)> {
    let e = entry(target, "fumi").ok()?;
    let secret = e.get_password().ok().filter(|s| !s.trim().is_empty())?;
    let user = e.get_attributes().ok().and_then(|a| a.get("username").cloned()).unwrap_or_default();
    Some((user, secret.trim().to_string()))
}

pub fn stored() -> Stored {
    Stored {
        fastmail: read(FASTMAIL).map(|(u, _)| u),
        icloud: read(ICLOUD).map(|(u, _)| u),
    }
}

pub fn forget() -> Result<(), String> {
    for target in [FASTMAIL, ICLOUD] {
        match entry(target, "fumi")?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(tr!("Credential Manager: {error}", error = e)),
        }
    }
    Ok(())
}

/// `bw` with the unlocked session: `BW_SESSION`, else `%USERPROFILE%\.bw_session`.
fn bw(args: &[&str]) -> Result<String, String> {
    let session = std::env::var("BW_SESSION")
        .ok()
        .or_else(|| std::fs::read_to_string(crate::saga::home().join(".bw_session")).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let out = Command::new("bw")
        .args(args)
        .env("BW_SESSION", session)
        .env("BW_NOINTERACTION", "true")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            tr!(
                "The Bitwarden CLI (bw) did not start: {error}. Install it with `winget install Bitwarden.CLI`.",
                error = e
            )
        })?;
    if !out.status.success() {
        // stderr carries bw's message, never an item (items go to stdout).
        return Err(format!("bw {}: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Copies both logins from Vaultwarden into Credential Manager. Needs `bw` unlocked at that moment.
pub fn load_from_vault(config: &Config) -> Result<String, String> {
    let status: Value = serde_json::from_str(&bw(&["status"])?).map_err(|_| tr!("bw status: unreadable answer"))?;
    if status["status"] != "unlocked" {
        return Err(tr!(
            "Vaultwarden is locked: unlock Bitwarden (`bw unlock`, then save the session to %USERPROFILE%\\.bw_session) and try again."
        ));
    }
    let _ = bw(&["sync"]);
    let mut loaded = Vec::new();
    for (target, label, item) in [
        (FASTMAIL, "Fastmail", &config.fastmail.vault_item),
        (ICLOUD, "iCloud", &config.icloud.vault_item),
    ] {
        if item.trim().is_empty() {
            continue;
        }
        let found: Value = serde_json::from_str(&bw(&["get", "item", item.trim()])?).map_err(|_| tr!("bw get item {item}: unreadable answer", item = item))?;
        let (user, secret) = (
            found["login"]["username"].as_str().unwrap_or_default(),
            found["login"]["password"].as_str().unwrap_or_default(),
        );
        if user.is_empty() || secret.is_empty() {
            return Err(tr!("The Vaultwarden item “{item}” needs a username and a password.", item = item));
        }
        entry(target, user)?
            .set_password(secret)
            .map_err(|e| tr!("Credential Manager: {error}", error = e))?;
        loaded.push(label);
    }
    if loaded.is_empty() {
        return Err(tr!("fumi.toml names no Vaultwarden item (fastmail.vault_item, icloud.vault_item)."));
    }
    let logins = loaded.join(&tr!(" and "));
    Ok(if loaded.len() > 1 {
        tr!("Loaded the {logins} logins from Vaultwarden.", logins = logins)
    } else {
        tr!("Loaded the {logins} login from Vaultwarden.", logins = logins)
    })
}
