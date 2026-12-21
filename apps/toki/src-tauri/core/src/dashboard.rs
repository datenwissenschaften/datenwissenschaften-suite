//! The month dashboard: hours and amounts per customer and project, budgets, unbilled hours.

use crate::budget::Budget;
use crate::{month, Result, Store};
use chrono::NaiveDate;
use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub quarters: u32,
    pub amount_cents: i64,
    /// Hours without a rate.
    pub unbilled_quarters: u32,
}

impl Totals {
    fn add(&mut self, other: &Totals) {
        self.quarters += other.quarters;
        self.amount_cents += other.amount_cents;
        self.unbilled_quarters += other.unbilled_quarters;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMonth {
    pub project_id: i64,
    pub name: String,
    pub totals: Totals,
    pub budget: Option<Budget>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerMonth {
    pub name: String,
    pub totals: Totals,
    pub projects: Vec<ProjectMonth>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Month {
    /// `March 2026`.
    pub label: String,
    pub customers: Vec<CustomerMonth>,
    pub totals: Totals,
}

impl Store {
    /// The month that starts on `first`: projects with hours in it, plus all projects not archived.
    pub fn month(&self, first: NaiveDate) -> Result<Month> {
        let last = month::last_day(first);
        let mut stmt = self.conn.prepare_cached(
            "SELECT p.id, p.name, c.name FROM project p JOIN customer c ON c.id = p.customer_id
             WHERE p.archived = 0 OR EXISTS (SELECT 1 FROM entry e WHERE e.project_id = p.id AND e.date BETWEEN ?1 AND ?2)
             ORDER BY c.name, p.name",
        )?;
        let projects = stmt.query_map([first, last], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let (mut customers, mut totals) = (Vec::<CustomerMonth>::new(), Totals::default());
        for project in projects {
            let (project_id, name, customer): (i64, String, String) = project?;
            let shown = ProjectMonth {
                project_id,
                name,
                totals: self.totals(project_id, first, last)?,
                budget: self.budget(project_id)?,
            };
            totals.add(&shown.totals);
            if customers.last().is_none_or(|c| c.name != customer) {
                customers.push(CustomerMonth {
                    name: customer,
                    totals: Totals::default(),
                    projects: Vec::new(),
                });
            }
            let current = customers.last_mut().expect("pushed above");
            current.totals.add(&shown.totals);
            current.projects.push(shown);
        }
        Ok(Month {
            label: month::label(first),
            customers,
            totals,
        })
    }

    /// One project's hours from `first` to `last`, each at the rate valid on its date. The amount
    /// is rounded to the cent once, for the sum.
    fn totals(&self, project_id: i64, first: NaiveDate, last: NaiveDate) -> Result<Totals> {
        let rates = self.rates_of(project_id)?;
        let mut stmt = self
            .conn
            .prepare_cached("SELECT date, quarters FROM entry WHERE project_id = ?1 AND date BETWEEN ?2 AND ?3")?;
        let entries = stmt.query_map(rusqlite::params![project_id, first, last], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let (mut totals, mut quarter_cents) = (Totals::default(), 0i64);
        for entry in entries {
            let (date, quarters): (NaiveDate, u32) = entry?;
            totals.quarters += quarters;
            match rates.on(date) {
                Some(cents) => quarter_cents += cents * i64::from(quarters),
                None => totals.unbilled_quarters += quarters,
            }
        }
        totals.amount_cents = (quarter_cents + 2) / 4; // half a cent rounds up
        Ok(totals)
    }
}
