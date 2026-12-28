//! The tray icon: a red dot while something needs attention, a click opens the window.

use crate::window;
use suite_i18n::tr;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{include_image, AppHandle, Listener, Wry};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const ID: &str = "yagura";
const QUIET: Image = include_image!("icons/32x32.png");
const ATTENTION: Image = include_image!("icons/attention.png");

pub fn create(handle: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(ID)
        .icon(QUIET)
        .tooltip("Yagura")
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
    if !cfg!(debug_assertions) {
        std::thread::spawn(pin_next_to_clock);
    }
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
    let menu = Menu::with_items(handle, &[&item("open", &tr!("Open Yagura"))?, &item("quit", &tr!("Quit Yagura"))?])?;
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

/// Restarts into the waiting version; installed for all users, Yagura only quits and the SYSTEM task installs it.
pub fn update_now(handle: &AppHandle) {
    match suite_updater::waiting(handle) {
        Some((_, true)) => suite_updater::restart(handle),
        _ => handle.exit(0),
    }
}

/// `attention`: how many things need it, `None` before the first read.
pub fn show(handle: &AppHandle, attention: Option<usize>) {
    let Some(tray) = handle.tray_by_id(ID) else { return };
    let text = match attention {
        None => tr!("reading the evidence"),
        Some(0) => tr!("nothing needs attention"),
        Some(1) => tr!("1 thing needs attention"),
        Some(n) => tr!("{count} things need attention", count = n),
    };
    let update = suite_updater::waiting(handle)
        .map(|(version, _)| format!("\n{}", tr!("Version {version} is ready", version = version)))
        .unwrap_or_default();
    let _ = tray.set_icon(Some(if attention.unwrap_or(0) > 0 { ATTENTION } else { QUIET }));
    let _ = tray.set_tooltip(Some(format!("Yagura: {text}{update}")));
}

/// Windows 11 hides new tray icons in the overflow, where nobody sees the dot. As Tomo does: once Explorer has listed
/// Yagura under NotifyIconSettings, mark it promoted, unless the user already chose.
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
            if path.eq_ignore_ascii_case(&exe.to_string_lossy()) {
                if key.get_value::<u32, _>("IsPromoted").is_err() {
                    let _ = key.set_value("IsPromoted", &1u32);
                }
                return;
            }
        }
    }
}
