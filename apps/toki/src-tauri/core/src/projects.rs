//! Projects: a customer's billable work, with an optional rate override, budget and PO.

use crate::error::invalid;
use crate::rates::{parse_history, Owner, Rate};
use crate::{duration, Result, Store};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use suite_i18n::tr;

/// A project as the settings screen shows and saves it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    /// `None` for a project that was never saved.
    pub id: Option<i64>,
    pub customer_id: i64,
    /// For example `PRJ-2026-01`.
    pub name: String,
    /// Empty means none.
    pub purchase_order: String,
    /// Hours as typed (`120`, `80.5`); empty means no budget.
    pub budget: String,
    /// Archived projects are no longer offered for new hours.
    pub archived: bool,
    /// Rates that override the customer's default, each valid from a date.
    pub rates: Vec<Rate>,
}

impl Store {
    /// All projects, by name.
    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id, customer_id, name, purchase_order, budget_quarters, archived FROM project ORDER BY name")?;
        let rows = stmt.query_map([], |r| {
            Ok(Project {
                id: r.get(0)?,
                customer_id: r.get(1)?,
                name: r.get(2)?,
                purchase_order: r.get(3)?,
                budget: r.get::<_, Option<u32>>(4)?.map(duration::hours).unwrap_or_default(),
                archived: r.get(5)?,
                rates: Vec::new(),
            })
        })?;
        let mut projects = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        for p in &mut projects {
            p.rates = self.rate_forms(Owner::Project, p.id.unwrap_or_default())?;
        }
        Ok(projects)
    }

    /// Inserts or updates the project with its whole rate history; returns its id.
    pub fn save_project(&self, project: &Project) -> Result<i64> {
        let name = project.name.trim();
        if name.is_empty() {
            return invalid(tr!("A project needs a name"));
        }
        let customer: Option<i64> = self
            .conn
            .query_row("SELECT id FROM customer WHERE id = ?1", [project.customer_id], |r| r.get(0))
            .optional()?;
        if customer.is_none() {
            return invalid(tr!("Choose the customer of {name}", name = name));
        }
        let taken: Option<i64> = self
            .conn
            .query_row("SELECT id FROM project WHERE name = ?1 AND id IS NOT ?2", params![name, project.id], |r| {
                r.get(0)
            })
            .optional()?;
        if taken.is_some() {
            return invalid(tr!("There is already a project named {name}", name = name));
        }
        let budget = match project.budget.trim() {
            "" => None,
            typed => Some(duration::parse_budget(typed)?),
        };
        let history = parse_history(&project.rates)?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO project (id, customer_id, name, purchase_order, budget_quarters, archived) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET customer_id = ?2, name = ?3, purchase_order = ?4, budget_quarters = ?5, archived = ?6",
            params![project.id, project.customer_id, name, project.purchase_order.trim(), budget, project.archived],
        )?;
        let id = project.id.unwrap_or_else(|| tx.last_insert_rowid());
        self.write_history(Owner::Project, id, &history)?;
        tx.commit()?;
        Ok(id)
    }

    /// Deletes a project with its rates. One with booked hours is refused: they are behind sent reports.
    pub fn delete_project(&self, id: i64) -> Result<()> {
        let (name, booked): (String, bool) = self.conn.query_row(
            "SELECT name, EXISTS (SELECT 1 FROM entry WHERE project_id = ?1) FROM project WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if booked {
            return invalid(tr!("{name} has booked hours, so it can't be deleted: archive it instead", name = name));
        }
        self.conn.execute("DELETE FROM project WHERE id = ?1", [id])?;
        Ok(())
    }
}
