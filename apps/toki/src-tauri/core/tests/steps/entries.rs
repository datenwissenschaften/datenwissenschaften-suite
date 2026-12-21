use super::{date, W};
use cucumber::{given, then, when};
use toki_core::duration;
use toki_core::entries::EntryKey;

impl W {
    fn key(&mut self, project: &str, task: &str, day: &str) -> EntryKey {
        EntryKey {
            date: date(day),
            project_id: self.project_id(project),
            task: task.to_string(),
        }
    }

    pub fn enter(&mut self, hours: &str, project: &str, task: &str, day: &str) -> Option<()> {
        let key = self.key(project, task, day);
        let result = duration::parse_entry(hours).and_then(|q| self.store().set_entry(&key, q, None));
        self.attempt(result)
    }
}

#[given(expr = "I entered {string} on {string} for {string} on {word}")]
fn entered(w: &mut W, hours: String, project: String, task: String, day: String) {
    w.enter(&hours, &project, &task, &day).expect("entry accepted");
}

#[when(expr = "I enter {string} on {string} for {string} on {word}")]
fn enter(w: &mut W, hours: String, project: String, task: String, day: String) {
    w.enter(&hours, &project, &task, &day);
}

#[when(expr = "I change the entry {string} on {word} to {string} with {string}")]
fn change(w: &mut W, old: String, day: String, new: String, hours: String) {
    let entries = w.store().day(date(&day)).unwrap().entries;
    let project = entries.into_iter().find(|e| e.task == old).expect("the entry to change").project;
    let (old, new) = (w.key(&project, &old, &day), w.key(&project, &new, &day));
    let result = duration::parse_entry(&hours).and_then(|q| w.store().set_entry(&new, q, Some(&old)));
    w.attempt(result);
}

#[then(expr = "{word} has {int} entry/entries")]
fn entry_count(w: &mut W, day: String, count: usize) {
    assert_eq!(w.store().day(date(&day)).unwrap().entries.len(), count);
}

#[then(expr = "{word} holds {int} quarter hours of {string} for {string}")]
fn holds(w: &mut W, day: String, quarters: u32, project: String, task: String) {
    let entries = w.store().day(date(&day)).unwrap().entries;
    let entry = entries.iter().find(|e| e.project == project && e.task == task);
    assert_eq!(entry.map(|e| e.quarters), Some(quarters), "{entries:?}");
}

#[then(expr = "{word} totals {int} quarter hours")]
fn totals(w: &mut W, day: String, quarters: u32) {
    assert_eq!(w.store().day(date(&day)).unwrap().quarters, quarters);
}

#[then(expr = "the entry is rejected with a message that mentions {string}")]
fn rejected(w: &mut W, needle: String) {
    assert!(w.failure().contains(&needle), "{}", w.failure());
}
