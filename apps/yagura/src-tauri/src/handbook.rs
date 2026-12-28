//! `http://handbook.localhost/` serves exactly one file, the PDF chosen in the settings, to WebView2's own PDF viewer.
//! The address in the request is ignored, so no other file can be asked for.

use crate::state::Yagura;
use tauri::http::{header, Response, StatusCode};
use tauri::{AppHandle, Manager};
use yagura_core::handbook::load;

pub fn serve(handle: &AppHandle) -> Response<Vec<u8>> {
    let pdf = handle.state::<Yagura>().lock().settings.handbook.clone();
    let (status, kind, body) = match pdf.ok_or_else(|| suite_i18n::tr!("no PDF is chosen in Settings")).and_then(|p| load(&p)) {
        Ok(bytes) => (StatusCode::OK, "application/pdf", bytes),
        Err(e) => (StatusCode::NOT_FOUND, "text/plain; charset=utf-8", e.into_bytes()),
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, header::HeaderValue::from_static("nosniff"));
    response
}
