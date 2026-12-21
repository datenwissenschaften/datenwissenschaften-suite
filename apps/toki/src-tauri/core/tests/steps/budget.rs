use super::W;
use cucumber::{given, then, when};
use toki_core::budget::{Budget, BudgetState};
use toki_core::duration;
use toki_core::projects::Project;

fn quarters(hours: &str) -> u32 {
    if hours == "0" {
        0
    } else {
        duration::parse_budget(hours).unwrap()
    }
}

fn state(name: &str) -> BudgetState {
    match name {
        "ok" => BudgetState::Ok,
        "warning" => BudgetState::Warning,
        "over" => BudgetState::Over,
        other => panic!("unknown budget state {other}"),
    }
}

#[given(expr = "a budget of {word} hours")]
fn a_budget(w: &mut W, hours: String) {
    w.budget = Some(Budget::of(quarters(&hours), 0));
}

#[when(expr = "{word} hours are booked")]
fn booked(w: &mut W, hours: String) {
    let budget = w.budget.as_ref().expect("a budget first").budget_quarters;
    w.budget = Some(Budget::of(budget, quarters(&hours)));
}

#[then(expr = "the budget is {string} at {int} %")]
fn budget_is(w: &mut W, expected: String, percent: u32) {
    let budget = w.budget.as_ref().unwrap();
    assert_eq!((budget.state, budget.percent), (state(&expected), percent));
}

#[given(expr = "a project {string} of {string} with a budget of {string} hours")]
fn project_with_budget(w: &mut W, name: String, customer: String, budget: String) {
    let project = Project {
        customer_id: w.customer_id(&customer),
        name,
        budget,
        ..Project::default()
    };
    w.store().save_project(&project).unwrap();
}

#[then(expr = "the budget of {string} is {string} at {int} %")]
fn project_budget(w: &mut W, project: String, expected: String, percent: u32) {
    let id = w.project_id(&project);
    let budget = w.store().budget(id).unwrap().expect("a budget");
    assert_eq!((budget.state, budget.percent), (state(&expected), percent));
}

#[then(expr = "{string} has no budget")]
fn no_budget(w: &mut W, project: String) {
    let id = w.project_id(&project);
    assert_eq!(w.store().budget(id).unwrap(), None);
}
