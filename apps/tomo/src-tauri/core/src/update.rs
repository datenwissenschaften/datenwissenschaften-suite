//! What Tomo says while a new version waits to be installed.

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
        format!("{} to update to {}", if self.restarts { "Restart" } else { "Quit" }, self.version)
    }

    pub fn tip(&self) -> String {
        let how = if self.restarts { "restart Tomo" } else { "quit Tomo to install it" };
        format!("{} is ready: {how}", self.version)
    }

    pub fn text(&self) -> String {
        let how = if self.restarts {
            "It installs when Tomo restarts."
        } else {
            "Quit Tomo to install it, then open it again after a minute."
        };
        format!("Tomo {} is ready. {how}", self.version)
    }
}

/// The tray tooltip. The update comes first: Windows cuts long tooltips off.
pub fn tooltip(waiting: Option<&Waiting>, fan: &str, sound: &str) -> String {
    let update = waiting.map(Waiting::tip).unwrap_or_default();
    let lines = ["Tomo", &update, fan, sound];
    lines.into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}
