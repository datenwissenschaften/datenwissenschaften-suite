//! Global hotkeys, registered only while their section is on (test mode: none at all), so they
//! never fight the old Kanade over the same keys.

use crate::kanade::Action;
use crate::state::Tomo;
use crate::{hako, log, saga, tray};
use suite_i18n::tr;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutEvent, ShortcutState};
use tomo_core::settings::Sections;

fn ctrl_alt(code: Code) -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), code)
}

/// Kanade: next output and microphone mute. Saga: its window. Hako: the strip.
fn keys(s: Sections) -> [(Shortcut, &'static str, bool); 4] {
    [
        (ctrl_alt(Code::F11), "Ctrl+Alt+F11", s.kanade),
        (ctrl_alt(Code::KeyM), "Ctrl+Alt+M", s.kanade),
        (ctrl_alt(Code::KeyF), "Ctrl+Alt+F", s.saga),
        (ctrl_alt(Code::KeyV), "Ctrl+Alt+V", s.hako),
    ]
}

pub fn sync(handle: &AppHandle, sections: Sections) {
    let shortcuts = handle.global_shortcut();
    for (key, label, on) in keys(sections) {
        let registered = shortcuts.is_registered(key);
        if on && !registered {
            if let Err(e) = shortcuts.register(key) {
                log::line(&format!("{label} not registered: {e}"));
                tray::notify(
                    handle,
                    "Tomo",
                    &tr!("{key} is already used by another program", key = label.replace("Ctrl", &tr!("Ctrl"))),
                );
            }
        } else if !on && registered {
            let _ = shortcuts.unregister(key);
        }
    }
}

pub fn on_shortcut(handle: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state != ShortcutState::Pressed {
        return;
    }
    let kanade = &handle.state::<Tomo>().kanade;
    let result = match shortcut.key {
        Code::F11 => kanade.send(Action::Next),
        Code::KeyM => kanade.send(Action::ToggleMute),
        Code::KeyF => {
            saga::toggle(handle);
            Ok(())
        }
        Code::KeyV => {
            hako::toggle(handle);
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(e) = result {
        log::line(&format!("hotkey: {e}"));
    }
}
