//! Steps for the model (learning) and the asking rules.

use crate::{ctx, model, tier, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use tomo_core::shizuka::context::{AudioKind, Context, Hour};
use tomo_core::shizuka::learning::{FeedbackKind, BIAS_LIMIT};
use tomo_core::shizuka::model::Model;

const APP: &str = "code.exe";

fn kind(name: &str) -> FeedbackKind {
    FeedbackKind::parse(name).unwrap_or_else(|| panic!("no feedback {name}"))
}

#[given("a new model")]
fn new_model(w: &mut W) {
    w.model = Model::default();
}

#[given("the model file:")]
fn model_file(w: &mut W, step: &Step) {
    w.model = Model::from_json(step.docstring.as_deref().unwrap_or_default());
}

#[then(expr = "the tolerance with {string} is higher than with {string}")]
fn audio_tolerance(w: &mut W, high: String, low: String) {
    let with = |name: &str| Context {
        audio: [AudioKind::Headphones, AudioKind::Music, AudioKind::Silent]
            .into_iter()
            .find(|a| a.name() == name)
            .expect("audio"),
        ..ctx(APP)
    };
    assert!(w.model.tolerance(&with(&high)) > w.model.tolerance(&with(&low)));
}

#[then(expr = "the tolerance at {string} is lower than at {string}")]
fn hour_tolerance(w: &mut W, low: String, high: String) {
    let at = |name: &str| Context {
        hour: if name == "night" { Hour::Night } else { Hour::Day },
        ..ctx(APP)
    };
    assert!(w.model.tolerance(&at(&low)) < w.model.tolerance(&at(&high)));
}

#[when(expr = "I answer {string} while {string} is focused")]
fn answer(w: &mut W, name: String, app: String) {
    w.before = w.model.tolerance(&ctx(&app));
    w.model.feedback(&ctx(&app), kind(&name));
}

#[when(expr = "I answer {string} {int} times while {string} is focused")]
fn answer_times(w: &mut W, name: String, times: u32, app: String) {
    (0..times).for_each(|_| w.model.feedback(&ctx(&app), kind(&name)));
}

#[then(expr = "the tolerance for {string} is lower than before")]
fn lower_than_before(w: &mut W, app: String) {
    assert!(w.model.tolerance(&ctx(&app)) < w.before);
}

#[then(expr = "every bias stays within {float}")]
fn within(w: &mut W, limit: f64) {
    assert_eq!(limit, BIAS_LIMIT);
    assert!(w.model.bias.values().flat_map(|t| t.values()).all(|v| v.abs() <= limit));
}

#[when(expr = "Auto wanted {string} but I chose {string} while {string} is focused")]
fn overridden(w: &mut W, auto: String, chosen: String, app: String) {
    w.model.override_tier(&ctx(&app), tier(&auto), tier(&chosen));
}

#[then(expr = "the app bias of {string} is positive")]
fn app_bias_positive(w: &mut W, app: String) {
    assert!(model(w).bias["app"][&app] > 0.0);
}

#[then(expr = "the app bias of {string} is {float}")]
fn app_bias(w: &mut W, app: String, value: f64) {
    assert_eq!(model(w).bias["app"][&app], value);
}

#[when("the model is saved and loaded again")]
fn roundtrip(w: &mut W) {
    w.saved = Some(w.model.clone());
    w.model = Model::from_json(&w.model.to_json());
}

#[then("the loaded biases equal the saved ones")]
fn equal_biases(w: &mut W) {
    assert_eq!(w.saved.as_ref().expect("saved").bias, w.model.bias);
}

#[then(expr = "the strongest learned biases are {string}")]
fn strongest(w: &mut W, expected: String) {
    let got: Vec<String> = w.model.top_biases(6).iter().map(|(k, v)| format!("{k} {v}")).collect();
    assert_eq!(got.join(", "), expected);
}

#[then("the model is new")]
fn is_new(w: &mut W) {
    assert_eq!(w.model, Model::default());
}
