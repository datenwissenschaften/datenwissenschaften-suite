//! The one tray icon next to the clock: left click opens the pop-up, right click has a menu.
//! A dot shows Shizuka's tier (green Quiet, blue Balanced, orange Performance), a red badge a muted microphone,
//! a white dot a new version waiting for a restart.

use crate::kanade::Action;
use crate::state::{lock, Tomo};
use crate::{fumi, hako, kumo, log, popup, saga, tray_icon};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Listener, Manager, Wry};
use tauri_plugin_notification::NotificationExt;
use tomo_core::update::Waiting;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

pub use crate::tray_look::{fan_tip, set_muted, set_tier, set_waiting, sound_tip, Look};

pub(crate) const ID: &str = "tomo";

pub fn create(handle: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(tray_icon::render(None, None, false))
        .tooltip("Tomo")
        .menu(&menu(handle)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                popup::toggle(tray.app_handle());
            }
        })
        .on_menu_event(|handle, event| on_menu(handle, event.id.as_ref()))
        .build(handle)?;
    std::thread::spawn(pin_next_to_clock);
    let h = handle.clone();
    handle.listen(suite_updater::READY, move |_| show_waiting(&h));
    // An update found before the listener was there.
    show_waiting(handle);
    Ok(())
}

/// The new version that waits for Tomo to restart or quit.
pub fn waiting(handle: &AppHandle) -> Option<Waiting> {
    suite_updater::waiting(handle).map(|(version, restarts)| Waiting { version, restarts })
}

fn show_waiting(handle: &AppHandle) {
    let Some(waiting) = waiting(handle) else { return };
    log::line(&format!("update: {}", waiting.tip()));
    set_waiting(handle, waiting);
    refresh_menu(handle);
}

/// Restarts into the waiting version; installed for all users, Tomo only quits and the SYSTEM task installs it.
pub fn update_now(handle: &AppHandle) {
    match waiting(handle) {
        Some(w) if w.restarts => suite_updater::restart(handle),
        _ => handle.exit(0),
    }
}

/// Windows 11 hides new tray icons in the overflow. Once Explorer has listed Tomo under
/// NotifyIconSettings, mark it promoted, unless the user already chose (IsPromoted 0 means they hid it).
fn pin_next_to_clock() {
    let Ok(exe) = std::env::current_exe() else { return };
    let root = RegKey::predef(HKEY_CURRENT_USER);
    for _ in 0..10 {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let Ok(settings) = root.open_subkey(r"Control Panel\NotifyIconSettings") else {
            continue;
        };
        for name in settings.enum_keys().flatten() {
            let Ok(key) = settings.open_subkey_with_flags(&name, KEY_READ | KEY_SET_VALUE) else {
                continue;
            };
            let path: String = key.get_value("ExecutablePath").unwrap_or_default();
            if !path.eq_ignore_ascii_case(&exe.to_string_lossy()) {
                continue;
            }
            if key.get_value::<u32, _>("IsPromoted").is_err() {
                match key.set_value("IsPromoted", &1u32) {
                    Ok(()) => log::line("tray icon pinned next to the clock"),
                    Err(e) => log::line(&format!("tray icon could not be pinned: {e}")),
                }
            }
            return;
        }
    }
}

fn menu(handle: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = lock(&handle.state::<Tomo>().settings).sections;
    let item = |id: &str, text: &str, on: bool| MenuItem::with_id(handle, id, text, on, None::<&str>);
    let line = || PredefinedMenuItem::separator(handle);
    let menu = Menu::with_items(
        handle,
        &[
            &item("open", "Open Tomo", true)?,
            &item("panel", "Kumo panel\tCtrl+Alt+K", true)?,
            &item("saga", "Saga (PDF search)\tCtrl+Alt+F", s.saga)?,
            &item("fumi", "Sort mail now", s.fumi)?,
            &item("hako", "Hako (clipboard)	Ctrl+Alt+V", s.hako)?,
            &line()?,
            &item("mode:auto", "Auto", s.shizuka)?,
            &item("mode:quiet", "Quiet", s.shizuka)?,
            &item("mode:balanced", "Balanced", s.shizuka)?,
            &item("mode:performance", "Performance", s.shizuka)?,
            &item("too_loud", "Too loud", s.shizuka)?,
            &item("more_power", "More power", s.shizuka)?,
            &line()?,
            &item("next", "Next output\tCtrl+Alt+F11", s.kanade)?,
            &item("mute", "Mute microphone\tCtrl+Alt+M", s.kanade)?,
            &line()?,
            &item("quit", "Quit Tomo", true)?,
        ],
    )?;
    if let Some(waiting) = waiting(handle) {
        menu.prepend_items(&[&item("update", &waiting.menu(), true)?, &line()?])?;
    }
    Ok(menu)
}

fn on_menu(handle: &AppHandle, id: &str) {
    let tomo = handle.state::<Tomo>();
    let result = match id {
        "open" => {
            popup::show(handle);
            Ok(())
        }
        "panel" => {
            kumo::toggle(handle);
            Ok(())
        }
        "saga" => {
            saga::toggle(handle);
            Ok(())
        }
        "fumi" => {
            fumi::run_now(handle);
            Ok(())
        }
        "hako" => {
            hako::toggle(handle);
            Ok(())
        }
        "next" => tomo.kanade.send(Action::Next),
        "mute" => tomo.kanade.send(Action::ToggleMute),
        "update" => {
            update_now(handle);
            Ok(())
        }
        "quit" => {
            handle.exit(0);
            Ok(())
        }
        _ => match id.split_once(':') {
            Some(("mode", mode)) => tomo.shizuka.dispatch(handle, "mode", Some(mode)),
            _ => tomo.shizuka.dispatch(handle, id, None),
        },
    };
    if let Err(e) = result {
        log::line(&format!("tray menu: {e}"));
    }
}

pub fn refresh_menu(handle: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (handle.tray_by_id(ID), menu(handle)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn notify(handle: &AppHandle, title: &str, body: &str) {
    if let Err(e) = handle.notification().builder().title(title).body(body).show() {
        log::line(&format!("notification failed: {e}"));
    }
}
