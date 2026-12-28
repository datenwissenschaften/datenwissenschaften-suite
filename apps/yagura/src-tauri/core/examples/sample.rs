//! Writes a synthetic evidence folder, ISMS handbook and settings to try Yagura from source (`make yagura-sample`).
//! Every name is invented. The acceptance suite uses the same builders.

use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::path::Path;

pub const STATUS: [&str; 11] = [
    "hosts",
    "wireguard",
    "mamori-status",
    "wazuh-alerts",
    "wazuh-agents",
    "uptime-monitors",
    "dns",
    "tools",
    "calendar",
    "ciso",
    "advisories",
];
pub const EVIDENCE: [&str; 6] = ["wazuh", "patching", "uptime", "trivy", "nmap", "nuclei"];

pub fn put(root: &Path, file: &str, text: &[u8]) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `path` is the file without `status/` and `.json`: a category, or a category and a host.
pub fn status(root: &Path, path: &str, at: DateTime<Utc>, facts: Value) {
    let (category, host) = path.split_once('/').unwrap_or((path, ""));
    let file = json!({ "v": 1, "category": category, "host": host, "received_at": at.to_rfc3339(), "facts": facts });
    put(root, &format!("status/{path}.json"), file.to_string().as_bytes());
}

pub fn evidence(root: &Path, category: &str, at: DateTime<Utc>, counts: Value, targets: Value) {
    let date = at.date_naive();
    let file = json!({ "v": 1, "category": category, "date": date, "received_at": at.to_rfc3339(), "counts": counts,
        "summary": format!("Synthetic **{category}** report.\n\n| Check | Result |\n| --- | --- |\n| one | ok |\n"), "targets": targets });
    put(root, &format!("evidence/{category}/{date}.json"), file.to_string().as_bytes());
}

pub fn alert(at: DateTime<Utc>, level: u64, rule: &str, agent: &str) -> Value {
    json!({ "at": at.to_rfc3339(), "level": level, "rule": rule, "description": format!("Synthetic rule {rule}"), "agent": agent,
        "location": "synthetic.log", "text": "An invented log line. <b>Shown as text, never as HTML</b>." })
}

pub fn wazuh(alerts: Vec<Value>, now: DateTime<Utc>) -> Value {
    json!({ "since": (now - Duration::hours(24)).to_rfc3339(), "total": 21, "events": 480, "by_level": { "10": 20, "12": 1 },
        "by_agent": { "host-a": 20, "laptop-a": 1 }, "alerts": alerts,
        "rules": [{ "id": "100", "description": "Synthetic rule 100", "level": 10, "count": 20, "agents": { "host-a": 20 } }] })
}

/// Facts with nothing to worry about.
pub fn healthy(category: &str, now: DateTime<Utc>) -> Value {
    let day = |days: i64| (now + Duration::days(days)).date_naive().to_string();
    let ago = |minutes: i64| (now - Duration::minutes(minutes)).to_rfc3339();
    match category {
        "hosts" => json!({ "systems": [
            { "name": "host-a", "status": "up", "cpu": 12.5, "memory": 41.0, "disk": 55.2, "uptime_seconds": 864000, "last_seen": ago(1), "agent_version": "1.0.0", "cores": 4 },
            { "name": "host-b", "status": "up", "cpu": null, "memory": null, "disk": 71.0, "uptime_seconds": 7200, "last_seen": null, "agent_version": null, "cores": 2 }] }),
        "wireguard" => json!({ "peers": [{ "name": "laptop-a", "endpoint": "192.0.2.10:51820", "allowed_ips": "198.51.100.2/32",
            "latest_handshake": ago(2), "received_bytes": 734003200, "sent_bytes": 52428800 }] }),
        "mamori-status" => json!({ "pending_updates": 3, "security_updates": 0, "reboot_required": false, "last_boot": ago(14400),
            "ufw": "active", "fail2ban": "active", "crowdsec": "active", "mamori_version": "2.0.0" }),
        "wazuh-alerts" => wazuh(vec![], now),
        "wazuh-agents" => json!({ "agents": [{ "name": "host-a", "status": "active", "last_seen": ago(1) },
            { "name": "laptop-a", "status": "disconnected", "last_seen": ago(600) }] }),
        "uptime-monitors" => json!({ "monitors": [
            { "name": "Website", "domain": "www.company.example", "status": "up", "day_percent": 100.0, "month_percent": 99.97 },
            { "name": "Vault", "domain": null, "status": "paused", "day_percent": 100.0, "month_percent": 100.0 }] }),
        "dns" => json!({ "queries": 18250, "blocked": 2190, "percent": 12.0 }),
        "tools" => json!({ "tools": [{ "name": "Register", "url": "https://register.company.example", "up": true }] }),
        "calendar" => json!({ "deadlines": [{ "name": "www.company.example", "kind": "certificate", "date": day(60), "error": null },
            { "name": "Internal audit", "kind": "isms", "date": day(90), "error": null },
            { "name": "company.example", "kind": "registration", "date": null, "error": null }] }),
        "ciso" => json!({ "url": "https://register.company.example/", 
            "assessments": [{ "name": "ISO 27001 internal audit", "framework": "ISO/IEC 27001", "total": 5,
                "by_result": { "compliant": 2, "partially_compliant": 1, "non_compliant": 1, "not_assessed": 1 } }],
            "requirements": [
                { "assessment": "ISO 27001 internal audit", "ref": "A.5.1", "name": "Policies for information security", "result": "compliant", "note": "" },
                { "assessment": "ISO 27001 internal audit", "ref": "A.5.9", "name": "Inventory of assets", "result": "compliant", "note": "" },
                { "assessment": "ISO 27001 internal audit", "ref": "A.8.1", "name": "User endpoint devices", "result": "partially_compliant", "note": "One synthetic device is missing." },
                { "assessment": "ISO 27001 internal audit", "ref": "A.8.13", "name": "Information backup", "result": "not_assessed", "note": "" },
                { "assessment": "ISO 27001 internal audit", "ref": "A.8.8", "name": "Technical vulnerabilities", "result": "non_compliant", "note": "" }],
            "risks": [{ "name": "Lost laptop", "current": "Medium", "residual": "Low", "treatment": "mitigate" }],
            "controls": [{ "name": "Yearly policy review", "status": "active", "due": day(-20) },
                { "name": "Supplier review", "status": "to_do", "due": day(40) },
                { "name": "Restore test", "status": "in_progress", "due": day(-5) }] }),
        "advisories" => json!({ "advisories": [] }),
        other => panic!("no such category: {other}"),
    }
}

/// Every expected category, fresh and with nothing to worry about.
pub fn all_healthy(root: &Path, now: DateTime<Utc>) {
    for category in STATUS {
        let path = if category == "mamori-status" { "mamori-status/host-a" } else { category };
        status(root, path, now, healthy(category, now));
    }
    for category in EVIDENCE {
        evidence(root, category, now, json!({ "critical": 0, "high": 0 }), json!([]));
    }
}

/// A small valid PDF, one line of text per page.
pub fn pdf(pages: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", kids.join(" ")),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    for i in 0..pages {
        let text = format!("BT /F1 24 Tf 72 740 Td (Synthetic ISMS handbook, page {}) Tj ET", i + 1);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>",
            5 + 2 * i
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()));
    }
    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let xref = out.len();
    out += &format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for offset in &offsets {
        out += &format!("{offset:010} 00000 n \n");
    }
    out += &format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1);
    out.into_bytes()
}

/// The sample: `folder` (evidence), `isms` (Markdown), `handbook.pdf` and `config/settings.json`.
pub fn write(out: &Path, now: DateTime<Utc>) {
    let root = &out.join("folder");
    let _ = std::fs::remove_file(out.join("config/seen.json")); // Start with nothing seen.
    let ago = |hours: i64| now - Duration::hours(hours);
    all_healthy(root, now);
    let mut hosts = healthy("hosts", now);
    hosts["systems"][1]["status"] = json!("down");
    status(root, "hosts", now, hosts);
    let mut alerts = vec![alert(ago(3), 12, "200", "laptop-a")];
    alerts.extend((0..20).map(|i| alert(ago(5) - Duration::minutes(i), 10, "100", "host-a")));
    status(root, "wazuh-alerts", now, wazuh(alerts, now));
    let mut mamori = healthy("mamori-status", now);
    (mamori["security_updates"], mamori["reboot_required"], mamori["ufw"]) = (json!(2), json!(true), json!("inactive"));
    status(root, "mamori-status/host-b", now, mamori);
    let mut monitors = healthy("uptime-monitors", now);
    monitors["monitors"][0]["status"] = json!("down");
    status(root, "uptime-monitors", now, monitors);
    let mut calendar = healthy("calendar", now);
    calendar["deadlines"][0]["date"] = json!((now + Duration::days(12)).date_naive());
    status(root, "calendar", now, calendar);
    status(root, "dns", ago(30), healthy("dns", now));
    let advisory = |n: i64| json!({ "title": format!("Synthetic advisory {n}"), "url": format!("https://advisories.example/{n}"), "published": ago(24 * n).to_rfc3339(), "summary": "An invented weakness in an invented product." });
    status(root, "advisories", now, json!({ "advisories": [advisory(1), advisory(2)] }));
    for week in 0..8 {
        evidence(
            root,
            "trivy",
            ago(24 * 7 * week),
            json!({ "critical": week / 3 + 1, "critical_fixable": 0, "high": 4 + week, "medium": 20 }),
            json!([{ "name": "registry.example/app:1.2", "counts": { "critical": week / 3 + 1, "high": 1 } }, { "name": "registry.example/web:3", "counts": { "critical": 0, "high": 3 + week } }]),
        );
    }
    put(root, "status/tools.json", b"{\"v\": 1, \"category\": \"tools\", \"rece");
    put(out, "isms/policy.md", b"# Synthetic policy\n");
    put(out, "handbook.pdf", &pdf(12));
    let settings = json!({ "folder": root, "inScope": ["host-a", "laptop-a", "Vault", "registry.example/app", "tablet-a", "www.company.example"],
        "handbook": out.join("handbook.pdf"), "handbookSources": out.join("isms") });
    put(out, "config/settings.json", settings.to_string().as_bytes());
}

#[allow(dead_code)] // The acceptance suite includes this file as a module.
fn main() {
    let out = std::path::absolute(std::env::args_os().nth(1).expect("the folder to write the sample to")).unwrap();
    write(&out, Utc::now());
    println!("sample written to {}", out.display());
}
