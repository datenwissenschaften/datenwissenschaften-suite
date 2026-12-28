//! Prints an HTML page to a PDF file with WebView2's own `PrintToPdf`, in a hidden window.

use crate::state::{err, Res};
use std::path::Path;
use std::sync::{Arc, Mutex};
use suite_i18n::tr;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::oneshot;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::PrintToPdfCompletedHandler;
use windows::core::{Interface, HSTRING};

/// A4 in inches, as WebView2's print settings want it.
const A4: (f64, f64) = (8.27, 11.69);

type Reply = Arc<Mutex<Option<oneshot::Sender<Res<()>>>>>;

fn reply(tx: &Reply, result: Res<()>) {
    if let Some(tx) = tx.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = tx.send(result);
    }
}

/// Saves `html` as the PDF `target`, replacing an older one.
pub async fn print(handle: &AppHandle, html: &str, target: &Path) -> Res<()> {
    let page = std::env::temp_dir().join(format!("toki-report-{}.html", std::process::id()));
    std::fs::write(&page, html).map_err(err)?;
    let url = Url::from_file_path(&page).map_err(|()| tr!("{path} is not a file path", path = page.display()))?;
    let (loaded, on_load) = oneshot::channel();
    let loaded = Mutex::new(Some(loaded));
    let window = WebviewWindowBuilder::new(handle, "report", WebviewUrl::External(url))
        .title("Toki report")
        .visible(false)
        .on_page_load(move |_, load| {
            if load.event() == PageLoadEvent::Finished {
                if let Some(tx) = loaded.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    let _ = tx.send(());
                }
            }
        })
        .build()
        .map_err(err)?;
    let printed = match on_load.await {
        Ok(()) => to_pdf(&window, target).await,
        Err(_) => Err(tr!("The report page did not load")),
    };
    let _ = window.destroy();
    let _ = std::fs::remove_file(&page);
    printed
}

async fn to_pdf(window: &WebviewWindow, target: &Path) -> Res<()> {
    let (tx, rx) = oneshot::channel();
    let tx: Reply = Arc::new(Mutex::new(Some(tx)));
    let (started, path) = (tx.clone(), HSTRING::from(target.as_os_str()));
    window
        .with_webview(move |wv| {
            // SAFETY: the controller belongs to this live webview and is used on its own thread.
            if let Err(e) = unsafe { start(&wv.controller(), &path, started.clone()) } {
                reply(&started, Err(e.message()));
            }
        })
        .map_err(err)?;
    let shown = target.display();
    rx.await
        .unwrap_or_else(|_| Err(tr!("Printing was interrupted")))
        .map_err(|e| tr!("{path} could not be written: {error}", path = shown, error = e))
}

unsafe fn start(controller: &ICoreWebView2Controller, path: &HSTRING, tx: Reply) -> windows::core::Result<()> {
    let core = controller.CoreWebView2()?;
    let env: ICoreWebView2Environment6 = core.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
    let settings = env.CreatePrintSettings()?;
    settings.SetShouldPrintBackgrounds(true)?;
    settings.SetShouldPrintHeaderAndFooter(false)?;
    settings.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
    settings.SetPageWidth(A4.0)?;
    settings.SetPageHeight(A4.1)?;
    let done = tx.clone();
    let handler = PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
        reply(
            &done,
            match hr {
                Err(e) => Err(e.message()),
                Ok(()) if ok => Ok(()),
                Ok(()) => Err(tr!("is it open in another program?")),
            },
        );
        Ok(())
    }));
    core.cast::<ICoreWebView2_7>()?.PrintToPdf(path, &settings, &handler)
}
