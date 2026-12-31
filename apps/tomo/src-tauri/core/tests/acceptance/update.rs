//! Steps for the notice that a new version is waiting.

use crate::W;
use cucumber::{given, then};
use tomo_core::update::{tooltip, Waiting};

#[given("no update is waiting")]
fn none(w: &mut W) {
    w.waiting = None;
}

#[given(regex = r#"^version "(.+)" is waiting$"#)]
fn waiting(w: &mut W, version: String) {
    w.waiting = Some(Waiting { version });
}

#[then("the tray menu offers no restart")]
fn no_entry(w: &mut W) {
    assert_eq!(w.waiting, None);
}

#[then(expr = "the tray menu offers {string}")]
fn entry(w: &mut W, text: String) {
    assert_eq!(w.waiting.as_ref().expect("an update").menu(), text);
}

#[then(expr = "the tray tooltip is {string}")]
fn tip(w: &mut W, text: String) {
    assert_eq!(tooltip(w.waiting.as_ref(), "", ""), text.replace("\\n", "\n"));
}

#[then(expr = "the notice says {string}")]
fn says(w: &mut W, text: String) {
    assert_eq!(w.waiting.as_ref().expect("an update").text(), text);
}
