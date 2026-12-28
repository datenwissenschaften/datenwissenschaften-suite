//! Hourly rates in euro cents, each valid from a date, and which one applies to an entry.

use crate::error::invalid;
use crate::money::{euros, parse_euros};
use crate::{Result, Store};
use chrono::NaiveDate;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use suite_i18n::tr;

/// One step of a rate history, as the user types and sees it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    /// `YYYY-MM-DD`.
    pub valid_from: String,
    /// Euros per hour: `95`, `95.50` or `95,50`.
    pub euros: String,
}

/// A checked rate history: `(valid from, cents per hour)`, oldest first.
pub type History = Vec<(NaiveDate, i64)>;

/// The rate valid on `date`: the newest one that started on or before it.
pub fn valid_on(history: &History, date: NaiveDate) -> Option<i64> {
    history.iter().rev().find(|(from, _)| *from <= date).map(|(_, cents)| *cents)
}

pub fn parse_date(text: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").or_else(|_| invalid(tr!("\"{text}\" is not a date (YYYY-MM-DD)", text = text)))
}

/// Checks a typed history and sorts it, oldest first. Two rates may not start on the same day.
pub fn parse_history(rates: &[Rate]) -> Result<History> {
    let mut history = rates
        .iter()
        .map(|r| Ok((parse_date(&r.valid_from)?, parse_euros(&r.euros)?)))
        .collect::<Result<History>>()?;
    history.sort();
    if let Some(w) = history.windows(2).find(|w| w[0].0 == w[1].0) {
        return invalid(tr!("Two rates start on {date}", date = w[0].0.format(&tr!("%Y-%m-%d"))));
    }
    Ok(history)
}

pub(crate) struct ProjectRates {
    own: History,
    customer: History,
}

impl ProjectRates {
    /// The project's override valid on `date`, else its customer's rate; `None` is unbilled.
    pub(crate) fn on(&self, date: NaiveDate) -> Option<i64> {
        valid_on(&self.own, date).or_else(|| valid_on(&self.customer, date))
    }
}

/// Rate tables: `customer_rate` and `project_rate` share one shape.
#[derive(Clone, Copy)]
pub(crate) enum Owner {
    Customer,
    Project,
}

impl Owner {
    fn table(self) -> &'static str {
        match self {
            Owner::Customer => "customer_rate",
            Owner::Project => "project_rate",
        }
    }
}

impl Store {
    /// The rate for the project's hours on `date`: its own override, else its customer's rate.
    /// `None` means the hours are unbilled.
    pub fn rate_on(&self, project_id: i64, date: NaiveDate) -> Result<Option<i64>> {
        Ok(self.rates_of(project_id)?.on(date))
    }

    /// The project's own and its customer's rate histories.
    pub(crate) fn rates_of(&self, project_id: i64) -> Result<ProjectRates> {
        let customer = self
            .conn
            .query_row("SELECT customer_id FROM project WHERE id = ?1", [project_id], |r| r.get(0))?;
        Ok(ProjectRates {
            own: self.history(Owner::Project, project_id)?,
            customer: self.history(Owner::Customer, customer)?,
        })
    }

    pub(crate) fn history(&self, owner: Owner, id: i64) -> Result<History> {
        let sql = format!("SELECT valid_from, cents_per_hour FROM {} WHERE owner = ?1 ORDER BY valid_from", owner.table());
        let mut stmt = self.conn.prepare_cached(&sql)?;
        let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<History>>()?)
    }

    pub(crate) fn write_history(&self, owner: Owner, id: i64, history: &History) -> Result<()> {
        let table = owner.table();
        self.conn.execute(&format!("DELETE FROM {table} WHERE owner = ?1"), [id])?;
        let mut insert = self.conn.prepare_cached(&format!("INSERT INTO {table} VALUES (?1, ?2, ?3)"))?;
        for (from, cents) in history {
            insert.execute(params![id, from, cents])?;
        }
        Ok(())
    }

    /// The history as the settings screen shows it.
    pub(crate) fn rate_forms(&self, owner: Owner, id: i64) -> Result<Vec<Rate>> {
        let history = self.history(owner, id)?;
        Ok(history
            .iter()
            .map(|(from, cents)| Rate {
                valid_from: from.to_string(),
                euros: euros(*cents),
            })
            .collect())
    }
}
