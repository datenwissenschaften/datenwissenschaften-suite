//! Small Windows helpers shared by the sections: processes, time, the cursor's monitor and COM.

pub mod audio;

use tomo_core::ichi::Rect;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    GetCurrentThread, OpenProcess, QueryFullProcessImageNameW, SetThreadPriority, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

/// Joins the calling thread to the multithreaded COM apartment (Core Audio needs COM).
pub fn com_init() {
    // SAFETY: plain COM initialisation for this thread; a second call just returns S_FALSE.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// The full executable path of process `pid`, if it may be queried.
pub fn exe_path(pid: u32) -> Option<String> {
    // SAFETY: the handle is closed below; the buffer outlives the call and its size is passed in.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle);
        ok.ok().map(|_| String::from_utf16_lossy(&buf[..size as usize]))
    }
}

/// The executable's file name, lower case, e.g. `vscodium.exe`.
pub fn exe_name(pid: u32) -> Option<String> {
    let path = exe_path(pid)?;
    path.rsplit('\\').next().map(str::to_lowercase)
}

/// Local hour (0-23) and a log timestamp.
pub fn local_time() -> (u32, String) {
    // SAFETY: GetLocalTime only fills in the returned struct.
    let t = unsafe { GetLocalTime() };
    let stamp = format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    (u32::from(t.wHour), stamp)
}

pub fn rect(r: RECT) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

/// The work area (screen minus taskbar) of the monitor under the mouse, and the mouse position.
pub fn cursor_work_area() -> (POINT, Rect, Rect) {
    let mut pt = POINT::default();
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: both out-parameters are valid locals.
    unsafe {
        let _ = GetCursorPos(&mut pt);
        let _ = GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    (pt, rect(info.rcWork), rect(info.rcMonitor))
}

/// Seconds since the Unix epoch.
pub fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// The primary display's work area.
pub fn primary_work_area() -> Rect {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a valid out-parameter; the origin always lies on the primary display.
    unsafe {
        let _ = GetMonitorInfoW(
            MonitorFromPoint(POINT::default(), windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY),
            &mut info,
        );
    }
    rect(info.rcWork)
}

/// Windows' background mode for the calling thread (low CPU, I/O and memory priority) until dropped.
pub struct BackgroundMode;

impl BackgroundMode {
    pub fn begin() -> BackgroundMode {
        // SAFETY: the pseudo handle of the calling thread needs no closing.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        BackgroundMode
    }
}

impl Drop for BackgroundMode {
    fn drop(&mut self) {
        // SAFETY: as in begin.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
    }
}
