//! Steps for the asking rules.

use crate::{ctx, W};
use cucumber::{given, then};
use tomo_core::shizuka::asking::AskTiming;
use tomo_core::shizuka::context::{Context, Fullscreen};
use tomo_core::shizuka::learning::FeedbackKind;

const APP: &str = "code.exe";

#[given(expr = "Shizuka started at {float} s")]
fn started(w: &mut W, at: f64) {
    w.timing = Some(AskTiming {
        started: at,
        idle: 0.0,
        stable_for: 600.0,
        enabled: true,
    });
}

fn timing(w: &mut W) -> &mut AskTiming {
    w.timing.as_mut().expect("a start time")
}

fn asks(w: &W, now: f64) -> bool {
    let c = Context {
        fullscreen: w.gaming.then_some(Fullscreen::Game),
        ..ctx(APP)
    };
    w.model.should_ask(now, &c, w.timing.expect("a start time"))
}

#[then(expr = "it asks at {float} s")]
fn it_asks(w: &mut W, now: f64) {
    assert!(asks(w, now));
}

#[then(expr = "it does not ask at {float} s")]
fn no_ask(w: &mut W, now: f64) {
    assert!(!asks(w, now));
}

#[given(regex = r"^it asked at ([\d, and]+) s$")]
fn asked(w: &mut W, times: String) {
    for t in times.replace(" and ", ",").split(',').map(str::trim) {
        w.model.asked(t.parse().expect("seconds"));
    }
}

#[given(expr = "I have been idle for {float} s")]
fn idle(w: &mut W, secs: f64) {
    timing(w).idle = secs;
}

#[given("a game runs full screen")]
fn gaming(w: &mut W) {
    w.gaming = true;
}

#[given(expr = "the tier has been stable for {float} s")]
fn stable(w: &mut W, secs: f64) {
    timing(w).stable_for = secs;
}

#[given("questions are switched off")]
fn switched_off(w: &mut W) {
    timing(w).enabled = false;
}

#[given(expr = "I answered {string} {int} times")]
fn answered(w: &mut W, name: String, times: u32) {
    (0..times).for_each(|_| w.model.feedback(&ctx(APP), FeedbackKind::parse(&name).expect("feedback")));
}
