//! Ichi (window placement) as a section of Tomo. While on, a thread receives every new top-level
//! window from Windows (SetWinEventHook, no polling) and places the ones a rule names, once.

mod info;
mod place;

pub use info::info;

use crate::state::lock;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;
use tomo_core::ichi::{parse_rules, rule_for, Rule, RECHECKS};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EnumWindows, GetMessageW, PeekMessageW, PostThreadMessageW, TranslateMessage, EVENT_OBJECT_SHOW, MSG, OBJID_WINDOW, PM_NOREMOVE,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
};

thread_local! {
    /// The rules and the windows placed so far; lives on the hook thread.
    static PLACER: RefCell<(Vec<Rule>, HashSet<isize>)> = RefCell::new((Vec::new(), HashSet::new()));
}

#[derive(Default)]
pub struct Service {
    /// The hook thread's id while the section is on.
    thread: Mutex<Option<u32>>,
}

pub(super) fn rules() -> Vec<Rule> {
    let path = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(r"Ichi\rules.json");
    parse_rules(std::fs::read_to_string(path).ok().as_deref())
}

fn handle(hwnd: HWND) {
    if !place::is_app_window(hwnd) {
        return;
    }
    let Some(rule) =
        place::exe_of(hwnd).and_then(|exe| PLACER.with_borrow_mut(|(rules, placed)| rule_for(rules, &exe).filter(|_| placed.insert(hwnd.0 as isize)).cloned()))
    else {
        return;
    };
    place::place(hwnd, &rule);
    let raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut waited = 0.0;
        for at in RECHECKS {
            std::thread::sleep(Duration::from_secs_f64(at - waited));
            waited = at;
            place::recheck(HWND(raw as _), &rule);
        }
    });
}

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object == OBJID_WINDOW.0 && child == 0 && !hwnd.is_invalid() {
        handle(hwnd);
    }
}

unsafe extern "system" fn on_existing(hwnd: HWND, _: LPARAM) -> windows::core::BOOL {
    handle(hwnd);
    true.into()
}

fn run() {
    let rules = rules();
    crate::log::line(&format!("Ichi on with {} rule(s)", rules.len()));
    PLACER.with_borrow_mut(|p| *p = (rules, HashSet::new()));
    let mut msg = MSG::default();
    // SAFETY: the hook and message loop live on this thread; callbacks run here, between messages.
    unsafe {
        let _ = EnumWindows(Some(on_existing), LPARAM(0));
        let hook = SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(on_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWinEvent(hook);
    }
    crate::log::line("Ichi off");
}

impl Service {
    pub fn set_on(&self, on: bool) {
        let mut thread = lock(&self.thread);
        match (on, *thread) {
            (true, None) => {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let mut msg = MSG::default();
                    // SAFETY: creates this thread's message queue before its id is handed out.
                    let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
                    let _ = tx.send(unsafe { GetCurrentThreadId() });
                    run();
                });
                *thread = rx.recv().ok();
            }
            // SAFETY: posting WM_QUIT ends the hook thread's message loop.
            (false, Some(id)) => *thread = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) }.err().map(|_| id),
            _ => {}
        }
    }
}
