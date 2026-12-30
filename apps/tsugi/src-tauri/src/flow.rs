//! Flow Launcher: answers its requests, and keeps its plugin folder pointing at this Tsugi.

use crate::state::{settings_file, today};
use std::path::Path;
use tsugi_core::flow;
use tsugi_core::settings::Settings;

const ICON: &[u8] = include_bytes!("../icons/128x128.png");

pub fn answer(request: &str) -> String {
    let settings = settings_file().and_then(|file| Settings::load(&file));
    flow::answer(request, &settings, today()).to_string()
}

/// Writes the plugin when Flow Launcher is there and doesn't have this version. It loads new plugins when it starts.
pub fn install() {
    let written = || -> std::io::Result<()> {
        let Some(launcher) = std::env::var_os("APPDATA").map(|d| Path::new(&d).join("FlowLauncher")) else {
            return Ok(());
        };
        if !launcher.is_dir() {
            return Ok(());
        }
        let folder = launcher.join("Plugins").join("Tsugi");
        let exe = std::env::current_exe()?;
        let plugin = serde_json::to_vec_pretty(&flow::plugin(&exe.to_string_lossy(), env!("CARGO_PKG_VERSION")))?;
        for (name, bytes) in [("icon.png", ICON), ("plugin.json", &plugin)] {
            let file = folder.join(name);
            if std::fs::read(&file).ok().as_deref() != Some(bytes) {
                std::fs::create_dir_all(&folder)?;
                std::fs::write(file, bytes)?;
            }
        }
        Ok(())
    };
    if let Err(e) = written() {
        eprintln!("Flow Launcher plugin: {e}");
    }
}
