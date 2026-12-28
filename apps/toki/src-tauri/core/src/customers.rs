//! Customers: who is billed, at which default rate, and where their reports go.

use crate::error::invalid;
use crate::rates::{parse_history, Owner, Rate};
use crate::{Result, Store};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use suite_i18n::tr;

/// A customer as the settings screen shows and saves it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Customer {
    /// `None` for a customer that was never saved.
    pub id: Option<i64>,
    pub name: String,
    /// Used in "Approved by …".
    pub short_name: String,
    /// Address lines, separated by line breaks.
    pub address: String,
    /// Where this customer's reports are saved; empty means Documents.
    pub report_folder: String,
    /// Default hourly rates, each valid from a date.
    pub rates: Vec<Rate>,
}

impl Store {
    /// All customers, by name.
    pub fn customers(&self) -> Result<Vec<Customer>> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT id, name, short_name, address, report_folder FROM customer ORDER BY name")?;
        let rows = stmt.query_map([], |r| {
            Ok(Customer {
                id: r.get(0)?,
                name: r.get(1)?,
                short_name: r.get(2)?,
                address: r.get(3)?,
                report_folder: r.get(4)?,
                rates: Vec::new(),
            })
        })?;
        let mut customers = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        for c in &mut customers {
            c.rates = self.rate_forms(Owner::Customer, c.id.unwrap_or_default())?;
        }
        Ok(customers)
    }

    /// Inserts or updates the customer with its whole rate history; returns its id.
    pub fn save_customer(&self, customer: &Customer) -> Result<i64> {
        let (name, short_name) = (customer.name.trim(), customer.short_name.trim());
        if name.is_empty() {
            return invalid(tr!("A customer needs a name"));
        }
        if short_name.is_empty() {
            return invalid(tr!("{name} needs a short name: reports say \"Approved by <short name>\"", name = name));
        }
        let taken: Option<i64> = self
            .conn
            .query_row("SELECT id FROM customer WHERE name = ?1 AND id IS NOT ?2", params![name, customer.id], |r| {
                r.get(0)
            })
            .optional()?;
        if taken.is_some() {
            return invalid(tr!("There is already a customer named {name}", name = name));
        }
        let history = parse_history(&customer.rates)?;
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO customer (id, name, short_name, address, report_folder) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET name = ?2, short_name = ?3, address = ?4, report_folder = ?5",
            params![customer.id, name, short_name, customer.address.trim(), customer.report_folder.trim()],
        )?;
        let id = customer.id.unwrap_or_else(|| tx.last_insert_rowid());
        self.write_history(Owner::Customer, id, &history)?;
        tx.commit()?;
        Ok(id)
    }

    /// Deletes a customer with its rates. One that still has projects is refused.
    pub fn delete_customer(&self, id: i64) -> Result<()> {
        let (name, projects): (String, bool) = self.conn.query_row(
            "SELECT name, EXISTS (SELECT 1 FROM project WHERE customer_id = ?1) FROM customer WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if projects {
            return invalid(tr!("{name} still has projects: delete its projects first", name = name));
        }
        self.conn.execute("DELETE FROM customer WHERE id = ?1", [id])?;
        Ok(())
    }
}
