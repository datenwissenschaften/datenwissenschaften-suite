use super::W;
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use toki_core::dashboard::{ProjectMonth, Totals};
use toki_core::duration::hours;
use toki_core::money::euros;
use toki_core::month;
use toki_core::projects::Project;

impl W {
    fn dashboard_project(&self, name: &str) -> &ProjectMonth {
        let month = self.month.as_ref().expect("a dashboard opened first");
        month
            .customers
            .iter()
            .flat_map(|c| &c.projects)
            .find(|p| p.name == name)
            .expect("project on the dashboard")
    }
}

fn shown(t: &Totals) -> (String, String, String) {
    (hours(t.quarters), euros(t.amount_cents), hours(t.unbilled_quarters))
}

#[when(expr = "I open the dashboard for {word}")]
fn open_dashboard(w: &mut W, typed: String) {
    let opened = month::parse(&typed).and_then(|first| w.store().month(first));
    w.month = w.attempt(opened);
}

#[then("the dashboard shows:")]
fn shows(w: &mut W, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    let month = w.month.as_ref().unwrap();
    let got: Vec<Vec<String>> = month
        .customers
        .iter()
        .flat_map(|c| c.projects.iter().map(move |p| (c, p)))
        .map(|(c, p)| {
            let (h, a, u) = shown(&p.totals);
            vec![c.name.clone(), p.name.clone(), h, a, u]
        })
        .collect();
    assert_eq!(got, table.rows[1..].to_vec());
}

#[then(expr = "the customer {string} totals {word} hours, {word} euros and {word} unbilled hours")]
fn customer_totals(w: &mut W, name: String, h: String, a: String, u: String) {
    let month = w.month.as_ref().unwrap();
    let customer = month.customers.iter().find(|c| c.name == name).expect("customer on the dashboard");
    assert_eq!(shown(&customer.totals), (h, a, u));
}

#[then(expr = "the month {string} totals {word} hours, {word} euros and {word} unbilled hours")]
fn month_totals(w: &mut W, label: String, h: String, a: String, u: String) {
    let month = w.month.as_ref().unwrap();
    assert_eq!((month.label.clone(), shown(&month.totals)), (label, (h, a, u)));
}

#[then(expr = "the dashboard shows {string} at {int} % of its budget, state {string}")]
fn budget_shown(w: &mut W, name: String, percent: u32, state: String) {
    let budget = w.dashboard_project(&name).budget.clone().expect("a budget");
    assert_eq!((budget.percent, format!("{:?}", budget.state).to_lowercase()), (percent, state));
}

#[then(expr = "the dashboard shows no budget for {string}")]
fn no_budget(w: &mut W, name: String) {
    assert_eq!(w.dashboard_project(&name).budget, None);
}

#[then(expr = "the dashboard shows {string} earning {word} euros")]
fn earning(w: &mut W, name: String, amount: String) {
    assert_eq!(euros(w.dashboard_project(&name).totals.amount_cents), amount);
}

#[given(expr = "an archived project {string} of {string}")]
fn archived(w: &mut W, name: String, customer: String) {
    let project = Project {
        customer_id: w.customer_id(&customer),
        name,
        archived: true,
        ..Project::default()
    };
    w.store().save_project(&project).unwrap();
}

#[then(expr = "the dashboard lists {string} but not {string}")]
fn lists(w: &mut W, shown: String, hidden: String) {
    let month = w.month.as_ref().unwrap();
    let names: Vec<&str> = month.customers.iter().flat_map(|c| &c.projects).map(|p| p.name.as_str()).collect();
    assert!(names.contains(&shown.as_str()) && !names.contains(&hidden.as_str()), "{names:?}");
}

#[then(expr = "the dashboard is refused with a message that mentions {string}")]
fn refused(w: &mut W, needle: String) {
    assert!(w.failure().contains(&needle), "{}", w.failure());
}
