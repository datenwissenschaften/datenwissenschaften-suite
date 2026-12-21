use super::{date, W};
use cucumber::{given, then, when};
use toki_core::customers::Customer;
use toki_core::money::euros;
use toki_core::projects::Project;
use toki_core::rates::Rate;

/// `90.00 from 2026-01-01; 100.00 from 2026-07-01` as typed rates.
pub fn rates(text: &str) -> Vec<Rate> {
    text.split(';')
        .map(|r| {
            let (euros, from) = r.trim().split_once(" from ").expect("<euros> from <date>");
            Rate {
                valid_from: from.into(),
                euros: euros.into(),
            }
        })
        .collect()
}

#[given(expr = "a customer {string} with rates {string}")]
fn customer_with_rates(w: &mut W, name: String, typed: String) {
    let customer = Customer {
        short_name: name.clone(),
        name,
        rates: rates(&typed),
        ..Customer::default()
    };
    w.store().save_customer(&customer).unwrap();
}

#[when(expr = "I save a customer {string} with rates {string}")]
fn save_customer(w: &mut W, name: String, typed: String) {
    let customer = Customer {
        short_name: name.clone(),
        name,
        rates: rates(&typed),
        ..Customer::default()
    };
    let saved = w.store().save_customer(&customer);
    w.attempt(saved);
}

#[given(expr = "a project {string} of {string} with rates {string}")]
fn project_with_rates(w: &mut W, name: String, customer: String, typed: String) {
    let project = Project {
        customer_id: w.customer_id(&customer),
        name,
        rates: rates(&typed),
        ..Project::default()
    };
    w.store().save_project(&project).unwrap();
}

#[then(expr = "the customer {string} has rates {string}")]
fn has_rates(w: &mut W, name: String, typed: String) {
    let customers = w.store().customers().unwrap();
    let customer = customers.iter().find(|c| c.name == name).expect("customer");
    assert_eq!(customer.rates, rates(&typed));
}

#[then(expr = "saving fails with a message that mentions {string}")]
fn saving_fails(w: &mut W, needle: String) {
    assert!(w.failure().contains(&needle), "{}", w.failure());
}

#[then(expr = "the rate of {string} on {word} is {string}")]
fn rate_on(w: &mut W, project: String, day: String, expected: String) {
    let id = w.project_id(&project);
    let rate = w.store().rate_on(id, date(&day)).unwrap();
    assert_eq!(rate.map(euros).unwrap_or_else(|| "unbilled".into()), expected);
}
