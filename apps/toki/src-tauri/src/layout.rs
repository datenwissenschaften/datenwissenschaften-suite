//! The report's A4 layout, unchanged from the old fpdf Timesheets report: company top right,
//! title, PO and "Bill To" on the left, a bordered Task/Hours table, two signature lines, and
//! the logo and page number in the footer. Images are embedded, so the page needs no files.

use crate::state::Res;
use base64::Engine as _;
use suite_i18n::tr;
use toki_core::report::Report;

const STYLE: &str = include_str!("report.css");

pub fn html(r: &Report) -> Res<String> {
    let logo = image(&r.company.logo_path)?;
    let signature = image(&r.company.signature_path)?;
    let lines = |lines: &[&str]| lines.iter().map(|l| format!("<div>{}</div>", esc(l))).collect::<String>();
    let address: Vec<&str> = r.company.address.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let bill_to: Vec<&str> = r.bill_to.iter().map(String::as_str).collect();
    let rows: String = r
        .rows
        .iter()
        .map(|row| format!("<tr><td>{}</td><td class=\"hours\">{}</td></tr>", esc(&row.task), esc(&row.hours)))
        .collect();
    let po = r
        .purchase_order
        .as_deref()
        .map(|po| format!("<div class=\"po\">{}</div>", esc(po)))
        .unwrap_or_default();
    let signature = signature
        .map(|src| format!("<img class=\"signature\" src=\"{src}\" alt=\"\">"))
        .unwrap_or_default();
    // The logo sits in the page's bottom margin, so it repeats on every page. A margin box can't
    // scale an image given as content, so it is the box's background, fitted into it.
    let logo_rule = logo
        .map(|src| format!("@page {{ @bottom-center {{ content: \"\"; background-image: url(\"{src}\"); }} }}"))
        .unwrap_or_default();
    Ok(format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>{title}</title>
<style>{STYLE}{logo_rule}</style></head><body>
<header class="company"><div class="name">{company}</div><div class="address">{address}</div><div>Date: {date}</div></header>
<h1>{title}</h1>{po}
<section class="bill-to"><div>Bill To:</div><div class="customer">{bill_to}</div></section>
<table><thead><tr><th>Task</th><th class="hours">Hours</th></tr></thead>
<tbody>{rows}<tr class="total"><td>Total</td><td class="hours">{total}</td></tr></tbody></table>
<section class="signatures"><div class="line">{signature}<div class="rule"></div><div>{submitted}</div></div>
<div class="line"><div class="rule"></div><div>{approved}</div></div></section>
</body></html>"#,
        title = esc(&r.title),
        company = esc(&r.company.name),
        address = lines(&address),
        date = esc(&r.date),
        bill_to = lines(&bill_to),
        total = esc(&r.total),
        submitted = esc(&r.submitted_by),
        approved = esc(&r.approved_by),
    ))
}

/// The image at `path` as a data URL; `None` when no path is set.
fn image(path: &str) -> Res<Option<String>> {
    if path.is_empty() {
        return Ok(None);
    }
    let bytes = std::fs::read(path).map_err(|e| tr!("The image {path} could not be read: {error}. Check it in Settings.", path = path, error = e))?;
    let mime = if path.to_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" };
    Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
