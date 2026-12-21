//! The commands behind the screens: Toki's API boundary. Each one checks its input in
//! `toki-core` and runs on the open data file.

use crate::state::{App, Res};
use chrono::NaiveDate;
use serde::Serialize;
use tauri::State;
use toki_core::company::Company;
use toki_core::customers::Customer;
use toki_core::dashboard::Month;
use toki_core::entries::{Day, EntryKey};
use toki_core::projects::Project;
use toki_core::week::Week;
use toki_core::{duration, month};

/// The longest list of task suggestions shown while typing.
const SUGGESTIONS: usize = 8;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    data_file: String,
    /// Why the data file could not be opened; the other fields are then empty.
    data_error: Option<String>,
    theme: Option<String>,
    company: Company,
    customers: Vec<Customer>,
    projects: Vec<Project>,
}

/// Everything the settings screen and the project pickers need.
#[tauri::command]
pub fn overview(app: State<App>) -> Res<Overview> {
    let (company, customers, projects) = app.with(|s| Ok((s.company()?, s.customers()?, s.projects()?))).unwrap_or_default();
    Ok(Overview {
        data_file: app.data_file().display().to_string(),
        data_error: app.data_error(),
        theme: app.settings().theme.clone(),
        company,
        customers,
        projects,
    })
}

#[tauri::command]
pub fn theme_set(app: State<App>, theme: Option<String>) -> Res<()> {
    app.settings().theme = theme.filter(|t| t == "light" || t == "dark");
    app.save_settings()
}

#[tauri::command]
pub fn company_set(app: State<App>, company: Company) -> Res<()> {
    app.with(|s| s.set_company(&company))
}

#[tauri::command]
pub fn customer_save(app: State<App>, customer: Customer) -> Res<i64> {
    app.with(|s| s.save_customer(&customer))
}

#[tauri::command]
pub fn project_save(app: State<App>, project: Project) -> Res<i64> {
    app.with(|s| s.save_project(&project))
}

#[tauri::command]
pub fn customer_delete(app: State<App>, id: i64) -> Res<()> {
    app.with(|s| s.delete_customer(id))
}

#[tauri::command]
pub fn project_delete(app: State<App>, id: i64) -> Res<()> {
    app.with(|s| s.delete_project(id))
}

#[tauri::command]
pub fn day_get(app: State<App>, date: NaiveDate) -> Res<Day> {
    app.with(|s| s.day(date))
}

/// Sets the hours typed for `key` (blank or 0 removes the entry). `replacing` is the entry's
/// old key when its project or task was changed.
#[tauri::command]
pub fn entry_set(app: State<App>, key: EntryKey, hours: String, replacing: Option<EntryKey>) -> Res<()> {
    app.with(|s| s.set_entry(&key, duration::parse_entry(&hours)?, replacing.as_ref()))
}

#[tauri::command]
pub fn tasks_suggest(app: State<App>, project_id: i64, typed: String) -> Res<Vec<String>> {
    app.with(|s| s.suggest_tasks(project_id, &typed, SUGGESTIONS))
}

#[tauri::command]
pub fn week_get(app: State<App>, date: NaiveDate, added: Vec<(i64, String)>) -> Res<Week> {
    app.with(|s| s.week(date, &added))
}

#[tauri::command]
pub fn month_get(app: State<App>, month: String) -> Res<Month> {
    app.with(|s| s.month(month::parse(&month)?))
}
