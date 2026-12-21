//! Checks on Shizuka's control loop.

use crate::{list, status, tier, W};
use cucumber::then;
use tomo_core::shizuka::audio::OutputKind;
use tomo_core::shizuka::mode::Mode;
use tomo_core::shizuka::model::Model;

fn mode(name: &str) -> Mode {
    Mode::parse(name).unwrap_or_else(|| panic!("no mode {name}"))
}

#[then(expr = "it applies {string}")]
fn applies(w: &mut W, name: String) {
    assert_eq!(w.fx.apply, Some(tier(&name)));
}

#[then("it applies nothing")]
fn applies_nothing(w: &mut W) {
    assert_eq!(w.fx.apply, None);
}

#[then(expr = "the tier is {string}")]
fn the_tier(w: &mut W, name: String) {
    assert_eq!(w.ctl.as_ref().expect("Shizuka runs").tier(), tier(&name));
}

#[then(expr = "the mode is {string}")]
fn the_mode(w: &mut W, name: String) {
    assert_eq!(w.ctl.as_ref().expect("Shizuka runs").settings.mode, mode(&name));
}

#[then(expr = "the feedback log has {string}")]
fn log_has(w: &mut W, kind: String) {
    assert!(w.log.iter().any(|e| e.kind == kind), "{:?}", w.log);
}

#[then(expr = "the feedback log has {int} entry")]
fn log_count(w: &mut W, n: usize) {
    assert_eq!(w.log.len(), n);
}

#[then("the settings were saved")]
fn settings_saved(w: &mut W) {
    assert!(w.settings_saved);
}

#[then("the model was saved")]
fn model_saved(w: &mut W) {
    assert!(w.model_saved);
}

#[then("nothing was learned")]
fn nothing_learned(w: &mut W) {
    assert!(w.log.is_empty());
    assert_eq!(w.ctl.as_ref().expect("Shizuka runs").model, Model::default());
}

#[then(expr = "the modes were {string}")]
fn modes_were(w: &mut W, expected: String) {
    assert_eq!(w.modes, list(&expected).iter().map(|m| mode(m)).collect::<Vec<_>>());
}

#[then(expr = "the audio situation in the status is {string}")]
fn status_audio(w: &mut W, name: String) {
    assert_eq!(status(w)["audio"], name.as_str());
}

#[then(expr = "the settings remember {string} as {string}")]
fn remembered(w: &mut W, device: String, kind: String) {
    let settings = &w.ctl.as_ref().expect("Shizuka runs").settings;
    assert_eq!(settings.outputs.get(&device).copied(), OutputKind::parse(&kind));
    assert!(w.settings_saved);
}

#[then(expr = "it asks how {string} is with {string}")]
fn asks_about(w: &mut W, name: String, app: String) {
    let q = w.fx.ask.as_ref().expect("a question");
    assert_eq!((q.tier, q.app.as_str()), (tier(&name), app.as_str()));
}

#[then("it does not ask")]
fn does_not_ask(w: &mut W) {
    assert_eq!(w.fx.ask, None);
}

#[then(expr = "the status has {string}")]
fn status_has(w: &mut W, keys: String) {
    let status = status(w);
    let mut got: Vec<&str> = status.as_object().expect("an object").keys().map(String::as_str).collect();
    let mut want = list(&keys);
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want);
}
