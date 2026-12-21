use super::{date, list, W};
use chrono::Duration;
use cucumber::gherkin::Step;
use cucumber::{then, when};
use toki_core::duration::{self, hours};
use toki_core::entries::EntryKey;
use toki_core::week::Week;

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

impl W {
    fn grid(&self) -> &Week {
        self.week.as_ref().expect("a week opened first")
    }
}

#[when(expr = "I open the week of {word}")]
fn open_week(w: &mut W, day: String) {
    w.week = Some(w.store().week(date(&day), &[]).unwrap());
}

#[when(expr = "I open the week of {word} with an added row {string} {string}")]
fn open_week_with(w: &mut W, day: String, project: String, task: String) {
    let added = [(w.project_id(&project), task)];
    w.week = Some(w.store().week(date(&day), &added).unwrap());
}

#[then(expr = "the week is {string} from {word} to {word}")]
fn week_is(w: &mut W, label: String, monday: String, sunday: String) {
    let week = w.grid();
    assert_eq!(
        (week.label.as_str(), week.days[0], week.days[6]),
        (label.as_str(), date(&monday), date(&sunday))
    );
}

#[then(expr = "the week before starts on {word} and the week after on {word}")]
fn neighbours(w: &mut W, previous: String, next: String) {
    assert_eq!((w.grid().previous, w.grid().next), (date(&previous), date(&next)));
}

#[then("the grid is:")]
fn grid_is(w: &mut W, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    let got: Vec<Vec<String>> = w
        .grid()
        .rows
        .iter()
        .map(|r| {
            let mut row = vec![r.project.clone(), r.task.clone()];
            row.extend(r.cells.iter().map(|&q| hours(q)));
            row.push(hours(r.quarters));
            row
        })
        .collect();
    assert_eq!(got, table.rows[1..].to_vec());
}

#[then(expr = "the day totals are {string} and the week totals {string}")]
fn day_totals(w: &mut W, days: String, total: String) {
    let got: Vec<String> = w.grid().day_quarters.iter().map(|&q| hours(q)).collect();
    assert_eq!((got, hours(w.grid().quarters)), (list(&days), total));
}

#[then(expr = "the grid has {int} rows")]
fn row_count(w: &mut W, count: usize) {
    assert_eq!(w.grid().rows.len(), count);
}

#[then(expr = "the last row is {string} {string} with {word} hours")]
fn last_row(w: &mut W, project: String, task: String, total: String) {
    let row = w.grid().rows.last().expect("a row");
    assert_eq!(
        (row.project.as_str(), row.task.as_str(), hours(row.quarters)),
        (project.as_str(), task.as_str(), total)
    );
}

#[when(expr = "I set the {string} {string} cell on {word} of the week of {word} to {string}")]
fn set_cell(w: &mut W, project: String, task: String, weekday: String, day: String, typed: String) {
    let week = w.store().week(date(&day), &[]).unwrap();
    let offset = DAYS.iter().position(|d| *d == weekday).expect("a weekday");
    let key = EntryKey {
        date: week.days[0] + Duration::days(offset as i64),
        project_id: w.project_id(&project),
        task,
    };
    let result = duration::parse_entry(&typed).and_then(|q| w.store().set_entry(&key, q, None));
    w.attempt(result);
}
