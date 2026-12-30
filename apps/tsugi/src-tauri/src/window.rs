//! The one window. Closing hides it; the tray icon and a second start bring it back.

use tauri::window::Color;
use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "main";

/// Built hidden at start (building windows later on the main thread would hang the app, see Tomo).
pub fn create(handle: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(handle, LABEL, WebviewUrl::App("index.html".into()))
        .title("Tsugi")
        .inner_size(1280.0, 800.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .decorations(false)
        .visible(false)
        // Cards are dragged inside the page; the native handler would swallow that. Tauri's drag regions
        // did not move this window (3.12.0), so the title bar uses the CSS property app-region.
        .disable_drag_drop_handler()
        // `tauri dev` serves the page from 127.0.0.1; an installed app never does.
        .on_navigation(|url| url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost") || (tauri::is_dev() && url.host_str() == Some("127.0.0.1")))
        .build()?;
    let dark = window.theme().is_ok_and(|t| t == Theme::Dark);
    let _ = window.set_background_color(Some(if dark { Color(0x1e, 0x1f, 0x22, 0xff) } else { Color(0xff, 0xff, 0xff, 0xff) }));
    let w = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = w.hide();
        }
    });
    Ok(())
}

pub fn show(handle: &AppHandle) {
    let Some(window) = handle.get_webview_window(LABEL) else { return };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}
