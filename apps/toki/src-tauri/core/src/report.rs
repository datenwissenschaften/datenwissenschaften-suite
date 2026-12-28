//! The performance report of one project and month, ready to lay out.

use crate::company::Company;
use crate::duration::hours;
use crate::error::invalid;
use crate::{month, Result, Store};
use chrono::NaiveDate;
use rusqlite::params;
use serde::Serialize;
use suite_i18n::tr;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    pub task: String,
    /// Two decimals: `2.25`.
    pub hours: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub company: Company,
    /// The day it was made, `YYYY-MM-DD`.
    pub date: String,
    /// `Performance Report March 2026`.
    pub title: String,
    /// `Purchase Order 4500123456`, when the project has one.
    pub purchase_order: Option<String>,
    /// The customer's name, then its address lines.
    pub bill_to: Vec<String>,
    /// Hours per task, by task.
    pub rows: Vec<ReportRow>,
    pub total: String,
    pub submitted_by: String,
    pub approved_by: String,
    pub file_name: String,
    /// The customer's report folder; empty means none was set.
    pub folder: String,
}

/// `Performance_Report_<project>_<Month>_<YYYY>.pdf`, with anything but ASCII letters and digits
/// in the project replaced by `-`.
pub fn file_name(project: &str, first: NaiveDate) -> String {
    let project: String = project.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("Performance_Report_{project}_{}.pdf", first.format("%B_%Y"))
}

impl Store {
    /// The report of the project for the month that starts on `first`, made on `today`.
    pub fn report(&self, project_id: i64, first: NaiveDate, today: NaiveDate) -> Result<Report> {
        let company = self.company()?;
        if company.name.is_empty() {
            return invalid(tr!("Fill in your company name in Settings first: reports are submitted by it"));
        }
        let (project, po, customer, short_name, address, folder): (String, String, String, String, String, String) = self.conn.query_row(
            "SELECT p.name, p.purchase_order, c.name, c.short_name, c.address, c.report_folder
                 FROM project p JOIN customer c ON c.id = p.customer_id WHERE p.id = ?1",
            [project_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )?;
        let mut stmt = self
            .conn
            .prepare_cached("SELECT task, sum(quarters) FROM entry WHERE project_id = ?1 AND date BETWEEN ?2 AND ?3 GROUP BY task ORDER BY task")?;
        let sums = stmt.query_map(params![project_id, first, month::last_day(first)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let sums = sums.collect::<rusqlite::Result<Vec<(String, u32)>>>()?;
        if sums.is_empty() {
            return invalid(tr!(
                "No hours on {project} in {month}: there is nothing to report",
                project = project,
                month = first.format(&tr!("%B %Y"))
            ));
        }
        let submitter = if company.submitted_by.is_empty() {
            &company.name
        } else {
            &company.submitted_by
        };
        Ok(Report {
            date: today.to_string(),
            title: format!("Performance Report {}", month::label(first)),
            purchase_order: (!po.is_empty()).then(|| format!("Purchase Order {po}")),
            bill_to: std::iter::once(customer)
                .chain(address.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from))
                .collect(),
            total: hours(sums.iter().map(|(_, q)| q).sum()),
            rows: sums.into_iter().map(|(task, q)| ReportRow { task, hours: hours(q) }).collect(),
            submitted_by: format!("Submitted by {submitter}"),
            approved_by: format!("Approved by {short_name}"),
            file_name: file_name(&project, first),
            folder,
            company,
        })
    }
}
