//! Making a performance report: the model from `toki-core`, laid out as HTML, printed to PDF
//! into the customer's report folder (Documents when none is set), then opened.

use crate::state::{err, App, Res};
use std::path::PathBuf;
use suite_i18n::tr;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use toki_core::month;

/// Returns the path of the saved PDF.
#[tauri::command]
pub async fn report_make(handle: AppHandle, app: State<'_, App>, project_id: i64, month: String) -> Res<String> {
    let first = month::parse(&month).map_err(err)?;
    let today = chrono::Local::now().date_naive();
    let report = app.with(|s| s.report(project_id, first, today))?;
    let folder = match report.folder.as_str() {
        "" => handle.path().document_dir().map_err(err)?,
        set => PathBuf::from(set),
    };
    std::fs::create_dir_all(&folder).map_err(|e| tr!("{path} could not be created: {error}", path = folder.display(), error = e))?;
    let target = folder.join(&report.file_name);
    crate::pdf::print(&handle, &crate::layout::html(&report)?, &target).await?;
    handle.opener().open_path(target.display().to_string(), None::<&str>).map_err(err)?;
    Ok(target.display().to_string())
}
