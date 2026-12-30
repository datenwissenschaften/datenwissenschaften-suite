//! The tray icon: a click opens the board, the tooltip says how full today is.

use crate::state::Tsugi;
use crate::window;
use suite_i18n::tr;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{include_image, AppHandle, Listener, Manager, Wry};
use tsugi_core::board::PLACES;

const ID: &str = "tsugi";
const ICON: Image = include_image!("icons/32x32.png");

pub fn create(handle: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(ICON)
        .menu(&menu(handle)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(tray.app_handle());
            }
        })
        .on_menu_event(|handle, event| match event.id.as_ref() {
            "open" => window::show(handle),
            "update" => update_now(handle),
            _ => handle.exit(0),
        })
        .build(handle)?;
    show(handle);
    let h = handle.clone();
    handle.listen(suite_updater::READY, move |_| {
        if let (Some(tray), Ok(menu)) = (h.tray_by_id(ID), menu(&h)) {
            let _ = tray.set_menu(Some(menu));
        }
        crate::state::show(&h);
    });
    Ok(())
}

fn menu(handle: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, text: &str| MenuItem::with_id(handle, id, text, true, None::<&str>);
    let menu = Menu::with_items(handle, &[&item("open", &tr!("Open Tsugi"))?, &item("quit", &tr!("Quit Tsugi"))?])?;
    if let Some((version, restarts)) = suite_updater::waiting(handle) {
        let text = if restarts {
            tr!("Restart to update to {version}", version = version)
        } else {
            tr!("Quit to update to {version}", version = version)
        };
        menu.prepend(&item("update", &text)?)?;
    }
    Ok(menu)
}

/// Restarts into the waiting version; installed for all users, Tsugi only quits and the SYSTEM task installs it.
pub fn update_now(handle: &AppHandle) {
    match suite_updater::waiting(handle) {
        Some((_, true)) => suite_updater::restart(handle),
        _ => handle.exit(0),
    }
}

pub fn show(handle: &AppHandle) {
    let Some(tray) = handle.tray_by_id(ID) else { return };
    let taken = handle
        .state::<Tsugi>()
        .lock()
        .board
        .as_ref()
        .map(|b| b.cards.iter().filter(|c| c.todo.takes_a_place()).count());
    let text = taken.map(|n| format!(": {}", tr!("{count} of {places} for today", count = n, places = PLACES)));
    let _ = tray.set_tooltip(Some(format!("Tsugi{}", text.unwrap_or_default())));
}
