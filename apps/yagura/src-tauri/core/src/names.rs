//! What a category, a kind of deadline, a date or a percentage is called on screen.

use chrono::NaiveDate;
use suite_i18n::tr;

/// `evidence/trivy` as people say it; an unknown category keeps its own name.
pub fn category(key: &str) -> String {
    match key {
        "status/hosts" => tr!("Servers"),
        "status/wireguard" => tr!("VPN connections"),
        "status/mamori-status" => tr!("Server hardening"),
        "status/wazuh-alerts" => tr!("Security alerts"),
        "status/wazuh-agents" => tr!("Monitored devices"),
        "status/uptime-monitors" => tr!("Availability"),
        "status/dns" => tr!("Name resolution (DNS)"),
        "status/tools" => tr!("Services"),
        "status/calendar" => tr!("Deadlines"),
        "status/advisories" => tr!("Advisories"),
        "evidence/wazuh" => tr!("Daily alert report"),
        "evidence/patching" => tr!("Updates"),
        "evidence/uptime" => tr!("Daily availability report"),
        "evidence/trivy" => tr!("Container images (Trivy)"),
        "evidence/nmap" => tr!("Network services (nmap)"),
        "evidence/nuclei" => tr!("Web services (nuclei)"),
        "evidence/scope" => tr!("Figures for the ISMS reports"),
        "evidence/scope-uptime-monitors" => tr!("Availability for the ISMS reports"),
        "evidence/scope-wazuh-alerts" => tr!("Alerts for the ISMS reports"),
        "evidence/backup-vaultwarden" => tr!("Backup: password manager"),
        "evidence/backup-postgres" => tr!("Backup: databases"),
        "evidence/backup-masters" => tr!("Backup: master files"),
        other => {
            let name = other.split_once('/').map_or(other, |(_, name)| name);
            if let Some(what) = name.strip_prefix("backup-") {
                tr!("Backup: {name}", name = what)
            } else if let Some(host) = name.strip_prefix("mamori-status-") {
                tr!("Server hardening: {name}", name = host)
            } else {
                name.into()
            }
        }
    }
}

/// The kind of a deadline.
pub fn kind(kind: &str) -> String {
    match kind {
        "certificate" => tr!("Certificate"),
        "registration" => tr!("Domain registration"),
        "isms" => tr!("ISMS"),
        other => other.into(),
    }
}

/// The ISMS's own deadlines have English names in the evidence.
pub fn deadline(name: &str) -> String {
    match name {
        "Internal audit" => tr!("Internal audit"),
        "Management review" => tr!("Management review"),
        "Access and supplier reviews" => tr!("Access and supplier reviews"),
        other => other.into(),
    }
}

pub fn date(date: NaiveDate) -> String {
    date.format(&tr!("%Y-%m-%d")).to_string()
}

/// `99.95 %` with the decimal sign of the language.
pub fn percent(value: f64) -> String {
    let text = format!("{value:.2}");
    let (whole, part) = text.split_once('.').unwrap_or((&text, "00"));
    tr!("{whole}.{part} %", whole = whole, part = part)
}
