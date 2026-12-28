// Printers from the Windows spooler, and printing through WebView2's own print API: silent to a chosen
// printer from Kami's print dialog, or the Windows print dialog.
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use suite_i18n::tr;
use tauri::WebviewWindow;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::PrintCompletedHandler;
use windows::core::{Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Graphics::Printing::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Printer {
    name: String,
    display_name: String,
    is_default: bool,
}

fn default_printer() -> Option<String> {
    unsafe {
        let mut len = 0u32;
        let _ = GetDefaultPrinterW(None, &mut len);
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        GetDefaultPrinterW(Some(PWSTR(buf.as_mut_ptr())), &mut len)
            .as_bool()
            .then(|| PWSTR(buf.as_mut_ptr()).to_string().ok())?
    }
}

pub fn printers() -> Vec<Printer> {
    let default = default_printer();
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    unsafe {
        let (mut needed, mut count) = (0u32, 0u32);
        let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut needed, &mut count);
        if needed == 0 {
            return vec![];
        }
        // u64 storage keeps the PRINTER_INFO_4W records pointer-aligned.
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), needed as usize);
        if EnumPrintersW(flags, PCWSTR::null(), 4, Some(bytes), &mut needed, &mut count).is_err() {
            return vec![];
        }
        std::slice::from_raw_parts(buf.as_ptr().cast::<PRINTER_INFO_4W>(), count as usize)
            .iter()
            .filter_map(|p| p.pPrinterName.to_string().ok())
            .map(|name| Printer {
                is_default: default.as_deref() == Some(name.as_str()),
                display_name: name.clone(),
                name,
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintOpts {
    /// false: show the Windows print dialog instead.
    #[serde(default)]
    silent: bool,
    device_name: Option<String>,
    copies: Option<i32>,
    #[serde(default)]
    landscape: bool,
    /// Page margin in inches (0 for PDF pages, which bring their own).
    #[serde(default)]
    margin: f64,
}

#[derive(Serialize)]
pub struct PrintResult {
    ok: bool,
    reason: Option<String>,
}

type Reply = Arc<Mutex<Option<tokio::sync::oneshot::Sender<PrintResult>>>>;

fn reply(tx: &Reply, ok: bool, reason: Option<String>) {
    if let Some(tx) = tx.lock().unwrap().take() {
        let _ = tx.send(PrintResult { ok, reason });
    }
}

pub async fn print(window: &WebviewWindow, opts: PrintOpts) -> PrintResult {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx: Reply = Arc::new(Mutex::new(Some(tx)));
    let tx2 = tx.clone();
    let started = window.with_webview(move |wv| {
        if let Err(e) = unsafe { start(wv.controller(), opts, tx2.clone()) } {
            reply(&tx2, false, Some(e.message()));
        }
    });
    if let Err(e) = started {
        reply(&tx, false, Some(e.to_string()));
    }
    rx.await.unwrap_or(PrintResult {
        ok: false,
        reason: Some(tr!("Printing was interrupted")),
    })
}

unsafe fn start(controller: ICoreWebView2Controller, opts: PrintOpts, tx: Reply) -> windows::core::Result<()> {
    let core = controller.CoreWebView2()?;
    let core16: ICoreWebView2_16 = core.cast()?;
    if !opts.silent {
        core16.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM)?;
        reply(&tx, true, None);
        return Ok(());
    }
    let env: ICoreWebView2Environment6 = core.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
    let settings = env.CreatePrintSettings()?;
    settings.SetShouldPrintBackgrounds(true)?;
    settings.SetShouldPrintHeaderAndFooter(false)?;
    settings.SetScaleFactor(1.0)?;
    settings.SetOrientation(if opts.landscape {
        COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE
    } else {
        COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT
    })?;
    for set in [
        ICoreWebView2PrintSettings::SetMarginTop,
        ICoreWebView2PrintSettings::SetMarginBottom,
        ICoreWebView2PrintSettings::SetMarginLeft,
        ICoreWebView2PrintSettings::SetMarginRight,
    ] {
        set(&settings, opts.margin)?;
    }
    // The paper stays the printer's default (MediaSize Default), the pages are fitted onto it.
    let settings2: ICoreWebView2PrintSettings2 = settings.cast()?;
    if let Some(name) = &opts.device_name {
        settings2.SetPrinterName(&HSTRING::from(name.as_str()))?;
    }
    settings2.SetCopies(opts.copies.unwrap_or(1).clamp(1, 99))?;

    let done = tx.clone();
    let handler = PrintCompletedHandler::create(Box::new(move |hr, status| {
        match (hr, status) {
            (Err(e), _) => reply(&done, false, Some(e.message())),
            (_, COREWEBVIEW2_PRINT_STATUS_SUCCEEDED) => reply(&done, true, None),
            (_, COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE) => reply(&done, false, Some(tr!("The printer is not available"))),
            _ => reply(&done, false, Some(tr!("The printer reported an error"))),
        }
        Ok(())
    }));
    core16.Print(&settings, &handler)
}
