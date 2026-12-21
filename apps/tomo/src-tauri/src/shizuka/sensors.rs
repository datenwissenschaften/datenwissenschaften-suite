//! Readings that need no admin rights: CPU load, power source, full screen, idle time, focused app.

use tomo_core::shizuka::context::Fullscreen;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// Whole-machine CPU load in percent since the previous reading.
pub struct CpuMeter {
    last: (u64, u64),
}

fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

fn times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: three valid out-parameters.
    let _ = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    (ticks(idle), ticks(kernel) + ticks(user)) // kernel time includes idle time
}

impl CpuMeter {
    pub fn new() -> CpuMeter {
        CpuMeter { last: times() }
    }

    pub fn read(&mut self) -> f64 {
        let (idle, total) = times();
        let (d_idle, d_total) = (idle.saturating_sub(self.last.0), total.saturating_sub(self.last.1));
        self.last = (idle, total);
        if d_total == 0 {
            return 0.0;
        }
        (100.0 * (1.0 - d_idle as f64 / d_total as f64)).clamp(0.0, 100.0)
    }
}

pub fn on_ac() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: a valid out-parameter.
    unsafe { GetSystemPowerStatus(&mut status) }.map_or(true, |_| status.ACLineStatus != 0)
}

pub fn fullscreen() -> Option<Fullscreen> {
    // SAFETY: no arguments besides the returned state.
    match unsafe { SHQueryUserNotificationState() }.ok()? {
        QUNS_RUNNING_D3D_FULL_SCREEN => Some(Fullscreen::Game),
        QUNS_BUSY => Some(Fullscreen::Fullscreen),
        _ => None,
    }
}

pub fn idle_seconds() -> f64 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: a valid out-parameter with its size set.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0.0;
    }
    // SAFETY: no arguments.
    f64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime)) / 1000.0
}

/// The focused window's executable; `None` for Tomo's own windows (the app used before keeps the credit).
pub fn foreground_app() -> Option<String> {
    let mut pid = 0u32;
    // SAFETY: GetForegroundWindow has no arguments; the pid out-parameter is a valid local.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    (pid != 0 && pid != std::process::id()).then(|| crate::win::exe_name(pid)).flatten()
}
