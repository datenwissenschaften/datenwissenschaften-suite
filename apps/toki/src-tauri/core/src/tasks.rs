//! Task autocomplete: a project's earlier tasks, most recently used first.

use crate::{Result, Store};

impl Store {
    /// Up to `limit` earlier tasks of the project that `typed` starts, or one of whose words it starts.
    pub fn suggest_tasks(&self, project_id: i64, typed: &str, limit: usize) -> Result<Vec<String>> {
        let typed = typed.trim().to_lowercase();
        let mut stmt = self
            .conn
            .prepare_cached("SELECT task FROM entry WHERE project_id = ?1 GROUP BY task ORDER BY max(date) DESC, task")?;
        let tasks = stmt.query_map([project_id], |r| r.get::<_, String>(0))?;
        let mut found = Vec::new();
        for task in tasks {
            let task = task?;
            if matches(&task, &typed) {
                found.push(task);
                if found.len() == limit {
                    break;
                }
            }
        }
        Ok(found)
    }
}

fn matches(task: &str, typed: &str) -> bool {
    let task = task.to_lowercase();
    task.starts_with(typed) || task.split_whitespace().any(|word| word.starts_with(typed))
}
