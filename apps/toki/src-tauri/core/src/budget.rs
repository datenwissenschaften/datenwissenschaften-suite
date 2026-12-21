//! Hour budgets: how much of a project's budget is used, and when to warn.

use crate::{Result, Store};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BudgetState {
    Ok,
    /// 80 % or more used.
    Warning,
    /// 100 % or more used.
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    pub budget_quarters: u32,
    pub used_quarters: u32,
    /// Share used, rounded down.
    pub percent: u32,
    pub state: BudgetState,
}

impl Budget {
    pub fn of(budget_quarters: u32, used_quarters: u32) -> Self {
        let share = u64::from(used_quarters) * 100 / u64::from(budget_quarters.max(1));
        let percent = u32::try_from(share).unwrap_or(u32::MAX);
        let state = match percent {
            100.. => BudgetState::Over,
            80.. => BudgetState::Warning,
            _ => BudgetState::Ok,
        };
        Self {
            budget_quarters,
            used_quarters,
            percent,
            state,
        }
    }
}

impl Store {
    /// The project's budget against all hours booked on it; `None` without a budget.
    pub fn budget(&self, project_id: i64) -> Result<Option<Budget>> {
        let (budget, used): (Option<u32>, u32) = self.conn.query_row(
            "SELECT budget_quarters, (SELECT coalesce(sum(quarters), 0) FROM entry WHERE project_id = ?1)
             FROM project WHERE id = ?1",
            [project_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(budget.map(|b| Budget::of(b, used)))
    }
}
