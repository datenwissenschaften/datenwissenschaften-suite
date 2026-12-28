//! What Tomo says while a new version waits to be installed.

use suite_i18n::tr;

/// A newer version that is ready.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    pub version: String,
    /// Tomo installs it and starts again. Otherwise (installed for all users) only the SYSTEM task can
    /// install it, once Tomo has quit.
    pub restarts: bool,
}

impl Waiting {
    pub fn menu(&self) -> String {
        if self.restarts {
            tr!("Restart to update to {version}", version = self.version)
        } else {
            tr!("Quit to update to {version}", version = self.version)
        }
    }

    pub fn tip(&self) -> String {
        if self.restarts {
            tr!("{version} is ready: restart Tomo", version = self.version)
        } else {
            tr!("{version} is ready: quit Tomo to install it", version = self.version)
        }
    }

    pub fn text(&self) -> String {
        if self.restarts {
            tr!("Tomo {version} is ready. It installs when Tomo restarts.", version = self.version)
        } else {
            tr!(
                "Tomo {version} is ready. Quit Tomo to install it, then open it again after a minute.",
                version = self.version
            )
        }
    }
}

/// The tray tooltip. The update comes first: Windows cuts long tooltips off.
pub fn tooltip(waiting: Option<&Waiting>, fan: &str, sound: &str) -> String {
    let update = waiting.map(Waiting::tip).unwrap_or_default();
    let lines = ["Tomo", &update, fan, sound];
    lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}
