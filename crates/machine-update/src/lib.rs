//! The elevated half of the suite's updates. A SYSTEM scheduled task runs `suite-update.exe`, which installs
//! new signed releases of the apps installed for all users. A standard user may start the task but can't steer
//! it: everything it trusts is compiled in here (release URL, public key) or comes from HKLM. See
//! `docs/machine-install-implementation-plan.md` and `features/machine_update.feature`.

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use std::path::Path;

/// Who the suite's installers name as the publisher.
pub const PUBLISHER: &str = "Datenwissenschaften";
/// The suite's update key, the same as `plugins.updater.pubkey` in every app's `tauri.conf.json`.
pub const PUBKEY: &str =
    "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDk0QUVEQjY0OUQyRkY1MjAKUldRZzlTK2RaTnV1bElSZVkvTURxbzBSaVV6VkY4YkxVZVJGUWxHbmh6WkNEMjQ3clZNT2tSMjEK";
pub const RELEASES: &str = "https://github.com/datenwissenschaften/datenwissenschaften-suite/releases/";
/// The scheduled task; the apps start it (`schtasks /Run`) when they exit.
pub const TASK: &str = r"\Datenwissenschaften\Suite Update";
/// Quiet, keep the shortcuts as they are, all users.
pub const INSTALL_ARGS: [&str; 3] = ["/S", "/UPDATE", "/AllUsers"];

/// The suite's apps among the installed programs (name and publisher), so an app newer than this updater is updated
/// too. The signature still decides what is installed. Tomo last: its installer replaces `suite-update.exe` itself.
pub fn suite_apps(installed: impl IntoIterator<Item = (String, String)>) -> Vec<String> {
    let ours = |(name, publisher): (String, String)| {
        let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric());
        (publisher == PUBLISHER && plain).then_some(name)
    };
    let mut apps: Vec<String> = installed.into_iter().filter_map(ours).collect();
    apps.sort_by_key(|app| (app == "Tomo", app.clone()));
    apps
}

/// The update manifest of the latest stable release (GitHub's "latest" skips prereleases).
pub fn manifest_url(app: &str) -> String {
    format!("{RELEASES}latest/download/{}.json", app.to_lowercase())
}

/// A newer stable release, not yet verified.
#[derive(Debug, PartialEq)]
pub struct Offer {
    pub version: Version,
    pub url: String,
    pub signature: String,
}

/// What the manifest offers over the `installed` version: `None` unless it is newer and not a prerelease.
pub fn offer(installed: &str, manifest: &str) -> Result<Option<Offer>, String> {
    let m: serde_json::Value = serde_json::from_str(manifest).map_err(|e| format!("manifest: {e}"))?;
    let version = semver(m["version"].as_str().ok_or("manifest without a version")?)?;
    if !version.pre.is_empty() || version <= semver(installed)? {
        return Ok(None);
    }
    let p = &m["platforms"]["windows-x86_64"];
    let (Some(url), Some(signature)) = (p["url"].as_str(), p["signature"].as_str()) else {
        return Err("manifest without a Windows installer".into());
    };
    if !url.starts_with(&format!("{RELEASES}download/")) {
        return Err(format!("not a suite release: {url}"));
    }
    Ok(Some(Offer {
        version,
        url: url.into(),
        signature: signature.into(),
    }))
}

/// Checks the downloaded bytes as the Tauri updater does (minisign, `pubkey`), and that the signature's trusted
/// comment names this app's installer and the offered version, so neither another app's signed installer nor an
/// older signed release can be passed off as this update.
pub fn verify(app: &str, offer: &Offer, bytes: &[u8], pubkey: &str) -> Result<(), String> {
    let key = PublicKey::decode(&unbase64(pubkey)?).map_err(|e| format!("key: {e}"))?;
    let sig = Signature::decode(&unbase64(&offer.signature)?).map_err(|e| format!("signature: {e}"))?;
    key.verify(bytes, &sig, false).map_err(|e| format!("signature does not match: {e}"))?;
    // Only trusted now: `verify` also checked the signature over the trusted comment.
    let fields: Vec<&str> = sig.trusted_comment().split('\t').collect();
    let file = format!("file:{app}_{}_x64-setup.exe", offer.version);
    if !fields.contains(&file.as_str()) {
        return Err(format!("signed for another file, not {file}"));
    }
    let signed = fields.iter().find_map(|f| f.strip_prefix("version:")).map(semver);
    if signed != Some(Ok(offer.version.clone())) {
        return Err(format!("signed for another version, not {}", offer.version));
    }
    Ok(())
}

/// True while any process (any user) runs the exe: Windows refuses to open a running image for writing.
pub fn in_use(exe: &Path) -> bool {
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let open = std::fs::OpenOptions::new().write(true).open(exe);
    open.err().and_then(|e| e.raw_os_error()) == Some(ERROR_SHARING_VIOLATION)
}

/// The task definition for `schtasks /Create /XML`: SYSTEM runs `exe` at boot and every 4 hours. Signed-in users
/// get read and execute (start it), SYSTEM and administrators full control.
pub fn task_xml(exe: &Path) -> String {
    let exe = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>Datenwissenschaften</Author>
    <Description>Installs new signed Datenwissenschaften Suite releases for all users, never while an app runs.</Description>
    <SecurityDescriptor>D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;AU)</SecurityDescriptor>
  </RegistrationInfo>
  <Triggers>
    <BootTrigger><Enabled>true</Enabled></BootTrigger>
    <CalendarTrigger>
      <StartBoundary>2026-01-01T00:00:00</StartBoundary>
      <Repetition><Interval>PT4H</Interval><Duration>P1D</Duration></Repetition>
      <ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>
    </CalendarTrigger>
  </Triggers>
  <Principals>
    <Principal id="System"><UserId>S-1-5-18</UserId><RunLevel>HighestAvailable</RunLevel></Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT30M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="System">
    <Exec><Command>"{exe}"</Command></Exec>
  </Actions>
</Task>
"#
    )
}

fn semver(v: &str) -> Result<Version, String> {
    Version::parse(v.trim_start_matches('v')).map_err(|e| format!("version {v}: {e}"))
}

fn unbase64(s: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(s.trim()).map_err(|e| format!("base64: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("utf-8: {e}"))
}

#[cfg(test)]
mod tests {
    /// Every app's folder with its `tauri.conf.json`.
    fn apps() -> Vec<(String, serde_json::Value)> {
        let apps = std::fs::read_dir(format!("{}/../../apps", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let read = |dir: std::path::PathBuf| {
            let conf = std::fs::read_to_string(dir.join("tauri.conf.json")).ok()?;
            Some((dir.display().to_string(), serde_json::from_str(&conf).unwrap()))
        };
        let found: Vec<_> = apps.filter_map(|app| read(app.unwrap().path().join("src-tauri"))).collect();
        assert!(found.len() >= 6, "{found:?}");
        found
    }

    #[test]
    fn every_app_has_the_update_key_and_the_publisher() {
        for (app, conf) in apps() {
            assert_eq!(conf["plugins"]["updater"]["pubkey"], super::PUBKEY, "{app}");
            assert_eq!(conf["bundle"]["publisher"], super::PUBLISHER, "{app}");
        }
    }

    #[test]
    fn no_installer_leaves_a_desktop_shortcut() {
        for (dir, conf) in apps() {
            let hooks = conf["bundle"]["windows"]["nsis"]["installerHooks"].as_str().expect(&dir);
            let hooks = std::fs::read_to_string(format!("{dir}/{hooks}")).unwrap();
            assert!(hooks.contains(r#"Delete "$DESKTOP\${PRODUCTNAME}.lnk""#), "{dir}");
        }
    }
}
