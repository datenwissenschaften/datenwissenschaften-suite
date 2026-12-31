//! What Tomo says while a new version waits to be installed.

use suite_i18n::tr;

/// A newer version that is ready.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub version: String,
}

impl Waiting {
    pub fn menu(&self) -> String {
        tr!("Restart to update to {version}", version = self.version)
    }

    pub fn tip(&self) -> String {
        tr!("{version} is ready: restart Tomo", version = self.version)
    }

    pub fn text(&self) -> String {
        tr!("Tomo {version} is ready. It installs when Tomo restarts.", version = self.version)
    }
}

/// The tray tooltip. The update comes first: Windows cuts long tooltips off.
pub fn tooltip(waiting: Option<&Waiting>, fan: &str, sound: &str) -> String {
    let update = waiting.map(Waiting::tip).unwrap_or_default();
    let lines = ["Tomo", &update, fan, sound];
    lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}
