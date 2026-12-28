//! Entries: hours per (date, project, task), and the 24 h day limit.

use crate::duration::{shown_hours, QUARTERS_PER_DAY};
use crate::error::invalid;
use crate::{Result, Store};
use chrono::NaiveDate;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use suite_i18n::tr;

/// What identifies an entry. The task is compared without surrounding spaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryKey {
    pub date: NaiveDate,
    pub project_id: i64,
    pub task: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub project_id: i64,
    pub project: String,
    pub task: String,
    pub quarters: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date: NaiveDate,
    pub entries: Vec<Entry>,
    pub quarters: u32,
}

impl Store {
    /// Sets the hours of `key`; 0 removes the entry. `replacing` is the entry's old key when
    /// the user changed its project or task: its hours move to `key`.
    pub fn set_entry(&self, key: &EntryKey, quarters: u32, replacing: Option<&EntryKey>) -> Result<()> {
        let task = key.task.trim();
        if task.is_empty() {
            return invalid(tr!("An entry needs a task: what was the work?"));
        }
        if quarters > QUARTERS_PER_DAY {
            return invalid(tr!("{hours} h is more than a day holds (24 h)", hours = shown_hours(quarters)));
        }
        let delete = "DELETE FROM entry WHERE date = ?1 AND project_id = ?2 AND task = ?3";
        let tx = self.conn.unchecked_transaction()?;
        if let Some(old) = replacing {
            tx.execute(delete, params![old.date, old.project_id, old.task.trim()])?;
        }
        if quarters == 0 {
            tx.execute(delete, params![key.date, key.project_id, task])?;
        } else {
            tx.execute(
                "INSERT INTO entry (date, project_id, task, quarters) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (date, project_id, task) DO UPDATE SET quarters = ?4",
                params![key.date, key.project_id, task, quarters],
            )?;
        }
        // Checked after writing, so replaced and moved hours count once; failing rolls back.
        let total = day_total(&tx, key.date)?;
        if total > QUARTERS_PER_DAY {
            return invalid(tr!(
                "That makes {hours} h on {date}: a day holds at most 24 h",
                hours = shown_hours(total),
                date = key.date.format(&tr!("%Y-%m-%d"))
            ));
        }
        tx.commit()?;
        Ok(())
    }

    /// The entries of one day, by project and task.
    pub fn day(&self, date: NaiveDate) -> Result<Day> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT e.project_id, p.name, e.task, e.quarters FROM entry e JOIN project p ON p.id = e.project_id
             WHERE e.date = ?1 ORDER BY p.name, e.task",
        )?;
        let rows = stmt.query_map([date], |r| {
            Ok(Entry {
                project_id: r.get(0)?,
                project: r.get(1)?,
                task: r.get(2)?,
                quarters: r.get(3)?,
            })
        })?;
        let entries = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let quarters = entries.iter().map(|e| e.quarters).sum();
        Ok(Day { date, entries, quarters })
    }
}

fn day_total(conn: &rusqlite::Connection, date: NaiveDate) -> Result<u32> {
    Ok(conn.query_row("SELECT coalesce(sum(quarters), 0) FROM entry WHERE date = ?1", [date], |r| r.get(0))?)
}
