//! Keeps the NVIDIA GPU asleep: everyday apps get Windows' "Power saving" GPU preference.
//! Windows keys the choice by full exe path; Electron and WebView2 apps live in versioned folders,
//! so the paths come from the running processes. A choice made in Windows Settings is never overwritten.

use windows::Win32::System::ProcessStatus::EnumProcesses;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const POWER_SAVING: &str = "GpuPreference=1;";
/// Apps that never need the discrete GPU. Games and editors that might are left alone.
const APPS: [&str; 16] = [
    "chrome.exe",
    "msedgewebview2.exe",
    "seelen-ui.exe",
    "tabby.exe",
    "vscodium.exe",
    "discord.exe",
    "mailspring.exe",
    "fastmail.exe",
    "bitwarden.exe",
    "flow.launcher.exe",
    "datenwissenschaftenreader.exe",
    "pastebar.exe",
    "spotify.exe",
    "whatsapp.root.exe",
    "dropbox.exe",
    "claude.exe",
];

fn process_paths() -> Vec<String> {
    let mut pids = vec![0u32; 4096];
    let mut needed = 0u32;
    // SAFETY: the buffer and its size in bytes are passed together.
    if unsafe { EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &mut needed) }.is_err() {
        return Vec::new();
    }
    pids.truncate(needed as usize / 4);
    pids.into_iter().filter_map(crate::win::exe_path).collect()
}

/// Sets the preference for running listed apps that have none yet; returns the paths it set.
pub fn apply() -> std::io::Result<Vec<String>> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
    let mut changed = Vec::new();
    for path in process_paths() {
        let name = path.rsplit('\\').next().unwrap_or_default().to_lowercase();
        if !APPS.contains(&name.as_str()) || key.get_raw_value(&path).is_ok() || changed.contains(&path) {
            continue;
        }
        key.set_value(&path, &POWER_SAVING)?;
        changed.push(path);
    }
    Ok(changed)
}
