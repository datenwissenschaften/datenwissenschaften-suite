//! The Mail tab's calls. Logins go into Credential Manager from Vaultwarden and never come back out.

use super::logins::{self, Stored};
use super::{rules, rules_file, run_now, sent_log_file, Status};
use crate::state::{self, lock, Tomo};
use serde::Serialize;
use suite_i18n::tr;
use tauri::{AppHandle, State};
use tomo_core::settings::FumiSettings;

type Res<T> = Result<T, String>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    settings: FumiSettings,
    status: Status,
    logins: Stored,
    targets: [&'static str; 2],
    vault_items: [String; 2],
    rules_file: String,
    rules_error: Option<String>,
    sent_log: String,
}

#[tauri::command]
pub fn fumi_overview(handle: AppHandle, tomo: State<Tomo>) -> Overview {
    let (items, rules_error) = match rules(&handle) {
        Ok(r) => ([r.config.fastmail.vault_item.clone(), r.config.icloud.vault_item.clone()], None),
        Err(e) => (Default::default(), Some(e)),
    };
    Overview {
        settings: lock(&tomo.settings).fumi,
        status: tomo.fumi.status(),
        logins: logins::stored(),
        targets: [logins::FASTMAIL, logins::ICLOUD],
        vault_items: items,
        rules_file: rules_file(&handle).to_string_lossy().into_owned(),
        rules_error,
        sent_log: sent_log_file().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub fn fumi_settings_set(handle: AppHandle, interval_minutes: u32, sort_mail: bool, forward_invoices: bool) -> Res<()> {
    if interval_minutes == 0 {
        return Err(tr!("Fumi runs at most every minute."));
    }
    state::set_fumi(
        &handle,
        FumiSettings {
            interval_minutes,
            sort_mail,
            forward_invoices,
        },
    )
}

#[tauri::command]
pub fn fumi_run(handle: AppHandle) {
    run_now(&handle);
}

/// async: `bw` takes a few seconds.
#[tauri::command]
pub async fn fumi_load_logins(handle: AppHandle) -> Res<String> {
    let config = rules(&handle)?.config;
    tauri::async_runtime::spawn_blocking(move || logins::load_from_vault(&config))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn fumi_forget_logins() -> Res<()> {
    logins::forget()
}
