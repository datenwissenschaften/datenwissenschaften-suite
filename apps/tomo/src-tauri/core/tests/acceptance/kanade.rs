//! Steps for Kanade and Ichi.

use crate::{list, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use tomo_core::ichi::{parse_rules, rule_for, select, Display, Rect};
use tomo_core::kanade::{clean, next_output, KanadeConfig};

#[given(expr = "the outputs {string} are configured and {string} are connected")]
fn outputs(w: &mut W, configured: String, connected: String) {
    w.configured = list(&configured);
    w.connected = list(&connected);
}

#[when(expr = "the current output is {string}")]
fn current_output(w: &mut W, current: String) {
    w.next = next_output(&w.configured, &w.connected, Some(&current));
}

#[then(expr = "the next output is {string}")]
fn next_is(w: &mut W, expected: String) {
    assert_eq!(w.next.as_deref(), Some(expected.as_str()));
}

#[then("there is no next output")]
fn no_next(w: &mut W) {
    assert_eq!(w.next, None);
}

#[then(expr = "the device {string} is called {string}")]
fn cleaned(_w: &mut W, raw: String, expected: String) {
    assert_eq!(clean(&raw), expected);
}

#[given("the Kanade config:")]
fn kanade_config(w: &mut W, step: &Step) {
    w.kanade = Some(KanadeConfig::from_json(step.docstring.as_deref()));
}

#[then(expr = "the configured outputs are {string}")]
fn configured_outputs(w: &mut W, expected: String) {
    assert_eq!(w.kanade.as_ref().expect("config").outputs, list(&expected));
}

#[then(expr = "the configured microphone is {string}")]
fn configured_mic(w: &mut W, expected: String) {
    assert_eq!(w.kanade.as_ref().expect("config").microphone, expected);
}

#[given("the displays")]
fn displays(w: &mut W, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    w.displays = table.rows[1..]
        .iter()
        .map(|row| {
            let n = |i: usize| row[i].parse::<i32>().expect("a number");
            let rect = Rect {
                left: n(1),
                top: n(2),
                right: n(1) + n(3),
                bottom: n(2) + n(4),
            };
            (
                row[0].clone(),
                Display {
                    rect,
                    work: rect,
                    primary: row[5] == "yes",
                },
            )
        })
        .collect();
}

fn selected(w: &W, selector: &str) -> Option<String> {
    let list: Vec<Display> = w.displays.iter().map(|(_, d)| d.clone()).collect();
    select(selector, &list).map(|i| w.displays[i].0.clone())
}

#[then(expr = "{string} is the display {string}")]
fn is_display(w: &mut W, selector: String, name: String) {
    assert_eq!(selected(w, &selector), Some(name));
}

#[then(expr = "{string} is no display")]
fn no_display(w: &mut W, selector: String) {
    assert_eq!(selected(w, &selector), None);
}

#[given("the Ichi rules:")]
fn ichi_rules(w: &mut W, step: &Step) {
    w.rules = parse_rules(step.docstring.as_deref());
}

#[then(expr = "{string} goes to {string} maximized")]
fn goes_maximized(w: &mut W, exe: String, display: String) {
    let rule = rule_for(&w.rules, &exe).expect("a rule");
    assert_eq!((rule.display.as_str(), rule.maximize), (display.as_str(), true));
}

#[then(expr = "{string} goes to {string} as it is")]
fn goes_as_is(w: &mut W, exe: String, display: String) {
    let rule = rule_for(&w.rules, &exe).expect("a rule");
    assert_eq!((rule.display.as_str(), rule.maximize), (display.as_str(), false));
}

#[then(expr = "{string} has no rule")]
fn no_rule(w: &mut W, exe: String) {
    assert_eq!(rule_for(&w.rules, &exe), None);
}
