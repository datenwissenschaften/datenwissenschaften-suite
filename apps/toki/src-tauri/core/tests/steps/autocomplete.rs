use super::{list, W};
use cucumber::{then, when};

#[when(expr = "I type {string} as a task of {string}")]
fn type_task(w: &mut W, typed: String, project: String) {
    let id = w.project_id(&project);
    w.suggestions = w.store().suggest_tasks(id, &typed, 10).unwrap();
}

#[then(expr = "the suggestions are {string}")]
fn suggestions(w: &mut W, expected: String) {
    assert_eq!(w.suggestions, list(&expected));
}

#[then("there are no suggestions")]
fn none(w: &mut W) {
    assert_eq!(w.suggestions, Vec::<String>::new());
}
