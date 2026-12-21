//! The week grid: one ISO week, a row per (project, task), a cell per day.

use crate::{Result, Store};
use chrono::{Datelike, Duration, NaiveDate};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekRow {
    pub project_id: i64,
    pub project: String,
    pub task: String,
    /// Quarter hours from Monday to Sunday.
    pub cells: [u32; 7],
    pub quarters: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    /// `2026-W10`.
    pub label: String,
    /// Monday to Sunday.
    pub days: [NaiveDate; 7],
    pub rows: Vec<WeekRow>,
    pub day_quarters: [u32; 7],
    pub quarters: u32,
    /// Mondays of the weeks before and after.
    pub previous: NaiveDate,
    pub next: NaiveDate,
}

impl Store {
    /// The ISO week that holds `day`. `added` are (project, task) rows the user added, kept after
    /// the rows with hours.
    pub fn week(&self, day: NaiveDate, added: &[(i64, String)]) -> Result<Week> {
        let monday = day - Duration::days(i64::from(day.weekday().num_days_from_monday()));
        let days: [NaiveDate; 7] = std::array::from_fn(|i| monday + Duration::days(i as i64));
        let mut rows = self.rows_with_hours(monday, days[6])?;
        for (project_id, task) in added {
            let task = task.trim();
            if task.is_empty() || rows.iter().any(|r| r.project_id == *project_id && r.task == task) {
                continue;
            }
            let project = self.conn.query_row("SELECT name FROM project WHERE id = ?1", [project_id], |r| r.get(0))?;
            rows.push(WeekRow {
                project_id: *project_id,
                project,
                task: task.to_string(),
                cells: [0; 7],
                quarters: 0,
            });
        }
        let day_quarters = std::array::from_fn(|i| rows.iter().map(|r| r.cells[i]).sum());
        let iso = monday.iso_week();
        Ok(Week {
            label: format!("{}-W{:02}", iso.year(), iso.week()),
            days,
            quarters: rows.iter().map(|r| r.quarters).sum(),
            rows,
            day_quarters,
            previous: monday - Duration::days(7),
            next: monday + Duration::days(7),
        })
    }

    fn rows_with_hours(&self, monday: NaiveDate, sunday: NaiveDate) -> Result<Vec<WeekRow>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT e.project_id, p.name, e.task, e.date, e.quarters FROM entry e JOIN project p ON p.id = e.project_id
             WHERE e.date BETWEEN ?1 AND ?2 ORDER BY p.name, e.task",
        )?;
        let mut cells = stmt.query([monday, sunday])?;
        let mut rows: Vec<WeekRow> = Vec::new();
        while let Some(r) = cells.next()? {
            let (project_id, task, date, quarters): (i64, String, NaiveDate, u32) = (r.get(0)?, r.get(2)?, r.get(3)?, r.get(4)?);
            if !rows.last().is_some_and(|row| row.project_id == project_id && row.task == task) {
                rows.push(WeekRow {
                    project_id,
                    project: r.get(1)?,
                    task,
                    cells: [0; 7],
                    quarters: 0,
                });
            }
            let row = rows.last_mut().expect("pushed above");
            row.cells[(date - monday).num_days() as usize] = quarters;
            row.quarters += quarters;
        }
        Ok(rows)
    }
}
