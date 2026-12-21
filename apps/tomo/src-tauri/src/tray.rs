//! The one tray icon next to the clock: left click opens the pop-up, right click has a menu.
//! A dot shows Shizuka's tier (green Quiet, blue Balanced, orange Performance), a red badge a muted microphone.

use crate::kanade::Action;
use crate::state::{lock, Tomo};
use crate::{klaus, log, popup, tray_icon};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_notification::NotificationExt;

pub use crate::tray_look::{fan_tip, set_muted, set_tier, sound_tip, Look};

pub(crate) const ID: &str = "tomo";

pub fn create(handle: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(tray_icon::render(None, None))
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
    Ok(())
}

fn menu(handle: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = lock(&handle.state::<Tomo>().settings).sections;
    let item = |id: &str, text: &str, on: bool| MenuItem::with_id(handle, id, text, on, None::<&str>);
    let line = || PredefinedMenuItem::separator(handle);
    Menu::with_items(
        handle,
        &[
            &item("open", "Open Tomo", true)?,
            &item("panel", "Klaus panel\tCtrl+Alt+K", true)?,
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
    )
}

fn on_menu(handle: &AppHandle, id: &str) {
    let tomo = handle.state::<Tomo>();
    let result = match id {
        "open" => {
            popup::show(handle);
            Ok(())
        }
        "panel" => {
            klaus::toggle(handle);
            Ok(())
        }
        "next" => tomo.kanade.send(Action::Next),
        "mute" => tomo.kanade.send(Action::ToggleMute),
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
