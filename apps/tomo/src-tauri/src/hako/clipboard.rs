//! The Windows clipboard for Hako: a message-only window that Windows tells about every change
//! (AddClipboardFormatListener, no polling), reading what may be kept, writing a clip back, and DPAPI.

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::time::Duration;
use suite_i18n::tr;
use tomo_core::hako::image::{self, Rgba};
use tomo_core::hako::{Content, Marks, Seal};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{LocalFree, HANDLE, HGLOBAL, HLOCAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW, RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, RegisterClassW,
    SetForegroundWindow, TranslateMessage, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
const CF_HDROP: u32 = 15;
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
/// Text and pictures larger than this are not kept.
const MAX_TEXT: usize = 1 << 20;
const MAX_IMAGE: usize = 20 << 20;

/// The listener window (an HWND as isize: HWND is not Send), and the clipboard version Hako wrote itself.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static OURS: AtomicU32 = AtomicU32::new(0);

fn format(name: PCWSTR) -> u32 {
    // SAFETY: registering a format name only returns its id.
    unsafe { RegisterClipboardFormatW(name) }
}

/// What was copied and by whom, or `None` when the change was Hako's own write.
pub struct Change {
    pub marks: Marks,
    pub source: String,
}

/// Runs the listener on this thread until WM_QUIT; `on_change` is called for every clipboard change. Reading
/// the content is left to `read`, so a private clip is never even read.
pub fn listen(on_change: fn(Change)) {
    thread_local!(static CALLBACK: std::cell::Cell<Option<fn(Change)>> = const { std::cell::Cell::new(None) });
    CALLBACK.set(Some(on_change));

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_CLIPBOARDUPDATE {
            // SAFETY: plain query of the clipboard's version.
            if unsafe { GetClipboardSequenceNumber() } != OURS.load(Ordering::SeqCst) {
                if let Some(f) = CALLBACK.get() {
                    f(Change {
                        marks: marks(),
                        source: source(),
                    });
                }
            }
            return LRESULT(0);
        }
        // SAFETY: the default handling for every other message.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    // SAFETY: the class, window, listener and message loop all live on this thread; the window is destroyed
    // before the thread ends.
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            lpszClassName: w!("TomoHako"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("TomoHako"),
            w!("Tomo Hako"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        ) else {
            return crate::log::line("Hako: no listener window");
        };
        WINDOW.store(hwnd.0 as isize, Ordering::SeqCst);
        if let Err(e) = AddClipboardFormatListener(hwnd) {
            crate::log::line(&format!("Hako: clipboard listener refused: {e}"));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = RemoveClipboardFormatListener(hwnd);
        WINDOW.store(0, Ordering::SeqCst);
        let _ = DestroyWindow(hwnd);
    }
}

fn window() -> HWND {
    HWND(WINDOW.load(Ordering::SeqCst) as _)
}

/// Opens the clipboard for this window; the copying app may still hold it for a moment.
fn open() -> Result<Opened, String> {
    for _ in 0..20 {
        // SAFETY: the window is ours; a failed open is retried.
        if unsafe { OpenClipboard(Some(window())) }.is_ok() {
            return Ok(Opened);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err(tr!("the clipboard stayed busy"))
}

struct Opened;
impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: closes the clipboard this thread opened.
        let _ = unsafe { CloseClipboard() };
    }
}

/// A clipboard format's bytes; the clipboard must be open.
fn bytes(format: u32) -> Option<Vec<u8>> {
    // SAFETY: the handle belongs to the open clipboard; it is locked only while copied.
    unsafe {
        let data = GetClipboardData(format).ok()?;
        let global = HGLOBAL(data.0);
        let ptr = GlobalLock(global);
        if ptr.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(ptr as *const u8, GlobalSize(global)).to_vec();
        let _ = GlobalUnlock(global);
        Some(out)
    }
}

fn available(format: u32) -> bool {
    // SAFETY: a plain query.
    unsafe { IsClipboardFormatAvailable(format) }.is_ok()
}

/// Windows' private marks (and KeePass'). An unreadable `CanIncludeInClipboardHistory` counts as "no".
fn marks() -> Marks {
    let history = format(w!("CanIncludeInClipboardHistory"));
    let history_allowed = available(history).then(|| {
        open()
            .ok()
            .and_then(|_open| bytes(history))
            .and_then(|b| b.get(..4).map(|d| u32::from_le_bytes(d.try_into().unwrap()) != 0))
            .unwrap_or(false)
    });
    Marks {
        exclude_from_monitors: available(format(w!("ExcludeClipboardContentFromMonitorProcessing"))),
        history_allowed,
        viewer_ignore: available(format(w!("Clipboard Viewer Ignore"))),
    }
}

/// The exe that owns the clipboard, else the one in front (some apps copy without an owner window).
fn source() -> String {
    // SAFETY: plain queries; the pid out-parameter is a valid local.
    let owner = unsafe { GetClipboardOwner() }.unwrap_or_else(|_| unsafe { GetForegroundWindow() });
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(owner, Some(&mut pid)) };
    crate::win::exe_name(pid).unwrap_or_default()
}

/// What is on the clipboard now, in Hako's order: files, then text, then a picture.
pub fn read() -> Result<Option<Content>, String> {
    let _open = open()?;
    if let Some(drop) = available(CF_HDROP).then(|| bytes_handle(CF_HDROP)).flatten() {
        let hdrop = HDROP(drop.0);
        // SAFETY: the handle is the open clipboard's HDROP; the buffers are sized from DragQueryFileW.
        let files = unsafe {
            (0..DragQueryFileW(hdrop, u32::MAX, None))
                .map(|i| {
                    let mut buf = vec![0u16; DragQueryFileW(hdrop, i, None) as usize + 1];
                    let n = DragQueryFileW(hdrop, i, Some(&mut buf)) as usize;
                    String::from_utf16_lossy(&buf[..n])
                })
                .collect()
        };
        return Ok(Some(Content::Files(files)));
    }
    if let Some(raw) = available(CF_UNICODETEXT).then(|| bytes(CF_UNICODETEXT)).flatten() {
        if raw.len() > MAX_TEXT * 2 {
            return Ok(None);
        }
        let wide: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        return Ok(Some(Content::Text(String::from_utf16_lossy(&wide))));
    }
    let png_format = format(w!("PNG"));
    let picture = if available(png_format) {
        bytes(png_format).and_then(|png| image::from_png(&png).ok().map(|rgba| (png, rgba)))
    } else {
        available(CF_DIB)
            .then(|| bytes(CF_DIB))
            .flatten()
            .and_then(|dib| image::from_dib(&dib))
            .and_then(|rgba| image::to_png(&rgba).ok().map(|png| (png, rgba)))
    };
    Ok(match picture {
        Some((png, rgba)) if png.len() <= MAX_IMAGE => Some(Content::Image {
            thumb: image::thumbnail(&rgba)?,
            png,
        }),
        _ => None,
    })
}

fn bytes_handle(format: u32) -> Option<HANDLE> {
    // SAFETY: the clipboard is open.
    unsafe { GetClipboardData(format) }.ok()
}

/// Puts a clip on the clipboard, marked as Hako's own so the listener doesn't record it again.
pub fn write(content: &Content) -> Result<(), String> {
    let open = open()?;
    // SAFETY: the clipboard is open for our window.
    unsafe { EmptyClipboard() }.map_err(|e| e.to_string())?;
    match content {
        Content::Text(text) => set(CF_UNICODETEXT, &wide(text))?,
        Content::Image { png, .. } => {
            set(format(w!("PNG")), png)?;
            let rgba: Rgba = image::from_png(png)?;
            set(CF_DIB, &image::to_dib(&rgba))?;
        }
        Content::Files(files) => {
            // DROPFILES: offset of the list (20), a point, fNC, fWide = 1; then the paths, double NUL-terminated.
            let mut drop: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
            for f in files {
                drop.extend(wide(f));
            }
            drop.extend([0, 0]);
            set(CF_HDROP, &drop)?;
        }
    }
    drop(open);
    // SAFETY: plain query, after the clipboard is closed (the listener sees this version).
    OURS.store(unsafe { GetClipboardSequenceNumber() }, Ordering::SeqCst);
    Ok(())
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn set(format: u32, data: &[u8]) -> Result<(), String> {
    // SAFETY: the memory is filled while locked; after SetClipboardData the clipboard owns it.
    unsafe {
        let global = GlobalAlloc(GMEM_MOVEABLE, data.len()).map_err(|e| e.to_string())?;
        let ptr = GlobalLock(global);
        if ptr.is_null() {
            return Err(tr!("no memory for the clipboard"));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
        let _ = GlobalUnlock(global);
        SetClipboardData(format, Some(HANDLE(global.0))).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The window in front, to paste into later.
pub fn foreground() -> isize {
    // SAFETY: a plain query.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Brings `window` back to the front and presses Ctrl+V there.
pub fn paste_into(window: isize) {
    // SAFETY: SetForegroundWindow takes any window handle (a stale one just fails); the inputs are valid locals.
    unsafe {
        let _ = SetForegroundWindow(HWND(window as _));
        std::thread::sleep(Duration::from_millis(80));
        let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let v = VIRTUAL_KEY(u16::from(b'V'));
        let inputs = [
            key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
            key(v, KEYBD_EVENT_FLAGS(0)),
            key(v, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

/// DPAPI for the signed-in user: only this Windows account on this PC can open what it seals.
pub struct Dpapi;

impl Dpapi {
    fn run(input: &[u8], protect: bool) -> Result<Vec<u8>, String> {
        let blob = CRYPT_INTEGER_BLOB {
            cbData: input.len() as u32,
            pbData: input.as_ptr() as *mut u8,
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: the input blob outlives the call; the output buffer is copied, then freed with LocalFree.
        unsafe {
            if protect {
                CryptProtectData(&blob, w!("Tomo Hako"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&blob, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            }
            .map_err(|e| format!("DPAPI: {e}"))?;
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
            Ok(bytes)
        }
    }
}

impl Seal for Dpapi {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Dpapi::run(plain, true)
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        Dpapi::run(sealed, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_seals_for_this_user_and_opens_again() {
        let plain = b"secret plan for Hako".as_slice();
        let sealed = Dpapi.seal(plain).unwrap();
        assert!(!sealed.windows(plain.len()).any(|w| w == plain));
        assert_eq!(Dpapi.open(&sealed).unwrap(), plain);
        let mut tampered = sealed.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(Dpapi.open(&tampered).is_err());
    }
}
