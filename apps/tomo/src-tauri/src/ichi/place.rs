//! Displays and window moves for Ichi.

use crate::log;
use tomo_core::ichi::{select, Display, Rule};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindow, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, IsZoomed, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    GW_OWNER, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, WS_EX_TOOLWINDOW,
};

const PRIMARY: u32 = 1; // MONITORINFOF_PRIMARY

unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    // SAFETY: `data` is the Vec passed by `monitors`, alive for the whole enumeration.
    let found = unsafe { &mut *(data.0 as *mut Vec<(HMONITOR, Display)>) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a valid out-parameter for a monitor Windows just reported.
    if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        let display = Display {
            rect: crate::win::rect(info.rcMonitor),
            work: crate::win::rect(info.rcWork),
            primary: info.dwFlags & PRIMARY != 0,
        };
        found.push((monitor, display));
    }
    true.into()
}

/// The connected displays, in physical pixels (Tomo is per-monitor DPI aware).
pub fn monitors() -> Vec<(HMONITOR, Display)> {
    let mut found: Vec<(HMONITOR, Display)> = Vec::new();
    // SAFETY: the callback only touches `found`, which outlives the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn target(selector: &str) -> Option<(HMONITOR, Display)> {
    let all = monitors();
    let displays: Vec<Display> = all.iter().map(|(_, d)| d.clone()).collect();
    select(selector, &displays).map(|i| all[i].clone())
}

/// A visible, ownerless, titled window that is not a tool window: an app's main window.
pub fn is_app_window(hwnd: HWND) -> bool {
    // SAFETY: read-only queries on a window handle (a stale handle just fails them).
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        IsWindowVisible(hwnd).as_bool() && GetWindow(hwnd, GW_OWNER).is_err() && ex & WS_EX_TOOLWINDOW.0 == 0 && GetWindowTextLengthW(hwnd) > 0
    }
}

pub fn exe_of(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: a valid out-parameter.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    crate::win::exe_name(pid)
}

pub fn place(hwnd: HWND, rule: &Rule) {
    let Some((_, display)) = target(&rule.display) else {
        return log::line(&format!("Ichi: {}: display '{}' not connected, leaving it", rule.exe, rule.display));
    };
    let w = display.work;
    let (width, height) = (w.width(), w.height());
    // SAFETY: window moves on a live handle; a maximized window can't move to another display, so restore first.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetWindowPos(
            hwnd,
            None,
            w.left + width / 8,
            w.top + height / 8,
            width * 3 / 4,
            height * 3 / 4,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        if rule.maximize {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
    }
    log::line(&format!("Ichi: placed {} on {}", rule.exe, rule.display));
}

/// Electron apps move themselves back to their saved bounds right after showing.
pub fn recheck(hwnd: HWND, rule: &Rule) {
    // SAFETY: read-only checks and a maximize on a window handle that may have closed meanwhile.
    unsafe {
        if !IsWindow(Some(hwnd)).as_bool() {
            return;
        }
        let Some((monitor, _)) = target(&rule.display) else { return };
        if MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) != monitor {
            log::line(&format!("Ichi: re-placing {} (it moved itself)", rule.exe));
            place(hwnd, rule);
        } else if rule.maximize && !IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
    }
}
