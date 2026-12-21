use super::{date, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use toki_core::company::Company;
use toki_core::customers::Customer;
use toki_core::month;
use toki_core::projects::Project;
use toki_core::report::{self, Report};

/// Address lines in a step are separated by `; `.
fn lines(text: &str) -> String {
    text.split("; ").collect::<Vec<_>>().join("\n")
}

impl W {
    fn made(&self) -> &Report {
        self.report.as_ref().expect("a report made first")
    }
}

#[given(expr = "the company {string} at {string} submitted by {string}")]
fn company(w: &mut W, name: String, address: String, submitted_by: String) {
    let company = Company {
        name,
        address: lines(&address),
        submitted_by,
        ..Company::default()
    };
    w.store().set_company(&company).unwrap();
}

#[given(expr = "a customer {string} with short name {string} at {string}")]
fn customer(w: &mut W, name: String, short_name: String, address: String) {
    let customer = Customer {
        name,
        short_name,
        address: lines(&address),
        ..Customer::default()
    };
    w.store().save_customer(&customer).unwrap();
}

#[given(expr = "a project {string} of {string} with purchase order {string}")]
fn project(w: &mut W, name: String, customer: String, purchase_order: String) {
    let project = Project {
        customer_id: w.customer_id(&customer),
        name,
        purchase_order,
        ..Project::default()
    };
    w.store().save_project(&project).unwrap();
}

#[when(expr = "I make the report for {string} and {word} on {word}")]
fn make(w: &mut W, project: String, typed: String, today: String) {
    let id = w.project_id(&project);
    let made = month::parse(&typed).and_then(|first| w.store().report(id, first, date(&today)));
    w.report = w.attempt(made);
}

#[then(expr = "the report title is {string}")]
fn title(w: &mut W, expected: String) {
    assert_eq!(w.made().title, expected);
}

#[then(expr = "the report says {string}")]
fn purchase_order(w: &mut W, expected: String) {
    assert_eq!(w.made().purchase_order, Some(expected));
}

#[then("the report has no purchase order")]
fn no_purchase_order(w: &mut W) {
    assert_eq!(w.made().purchase_order, None);
}

#[then(expr = "the report is dated {string}")]
fn dated(w: &mut W, expected: String) {
    assert_eq!(w.made().date, expected);
}

#[then("the report rows are:")]
fn rows(w: &mut W, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    let got: Vec<Vec<String>> = w.made().rows.iter().map(|r| vec![r.task.clone(), r.hours.clone()]).collect();
    assert_eq!(got, table.rows[1..].to_vec());
}

#[then(expr = "the report total is {string}")]
fn total(w: &mut W, expected: String) {
    assert_eq!(w.made().total, expected);
}

#[then(expr = "the report bills to {string}")]
fn bill_to(w: &mut W, expected: String) {
    assert_eq!(w.made().bill_to.join("; "), expected);
}

#[then(expr = "the report is {string} and {string}")]
fn signatures(w: &mut W, submitted: String, approved: String) {
    assert_eq!((w.made().submitted_by.clone(), w.made().approved_by.clone()), (submitted, approved));
}

#[then(expr = "the report file name is {string}")]
fn file(w: &mut W, expected: String) {
    assert_eq!(w.made().file_name, expected);
}

#[then(expr = "the report file name for {string} and {word} is {string}")]
fn file_for(_w: &mut W, project: String, typed: String, expected: String) {
    assert_eq!(report::file_name(&project, month::parse(&typed).unwrap()), expected);
}

#[then(expr = "the report is refused with a message that mentions {string}")]
fn refused(w: &mut W, needle: String) {
    assert!(w.failure().contains(&needle), "{}", w.failure());
}
