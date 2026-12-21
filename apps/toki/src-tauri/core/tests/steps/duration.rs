use super::W;
use cucumber::{then, when};
use toki_core::duration;

#[when(expr = "I type the duration {string}")]
fn type_duration(w: &mut W, typed: String) {
    w.parsed = Some(duration::parse(&typed).map_err(|e| e.to_string()));
}

#[when(expr = "I type the budget {string}")]
fn type_budget(w: &mut W, typed: String) {
    w.parsed = Some(duration::parse_budget(&typed).map_err(|e| e.to_string()));
}

#[then(expr = "it is {int} quarter hours")]
fn is_quarters(w: &mut W, quarters: u32) {
    assert_eq!(w.parsed, Some(Ok(quarters)));
}

#[then(expr = "it reads as {string} hours")]
fn reads_as(w: &mut W, hours: String) {
    let quarters = w.parsed.clone().expect("typed first").expect("accepted");
    assert_eq!(duration::hours(quarters), hours);
}

#[then(expr = "the duration is rejected with a message that mentions {string}")]
fn rejected(w: &mut W, needle: String) {
    let message = w.parsed.clone().expect("typed first").expect_err("should be rejected");
    assert!(message.contains(&needle), "{message}");
}
