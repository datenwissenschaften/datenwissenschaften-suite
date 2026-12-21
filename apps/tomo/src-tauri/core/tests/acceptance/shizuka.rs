//! Steps for demand, the governor, audio and the disk alarm.

use crate::{tier, W};
use cucumber::{given, then, when};
use tomo_core::shizuka::audio::{classify, guess_headphones, situation, OutputKind};
use tomo_core::shizuka::context::{Fullscreen, Hour};
use tomo_core::shizuka::disk::GB;
use tomo_core::shizuka::governor::Governor;
use tomo_core::shizuka::tier::{demand, tier_for, Tier};

#[when(expr = "the CPU load is {float} % over 8 s and {float} % over 90 s")]
fn load(w: &mut W, fast: f64, slow: f64) {
    w.demand = demand(fast, slow, None);
}

#[when(expr = "the CPU load is {float} % over 8 s and {float} % over 90 s while a game runs full screen")]
fn load_gaming(w: &mut W, fast: f64, slow: f64) {
    w.demand = demand(fast, slow, Some(Fullscreen::Game));
}

#[then(expr = "the wanted tier is {string}")]
fn wanted(w: &mut W, name: String) {
    assert_eq!(tier_for(w.demand), tier(&name));
}

#[then(expr = "the demand is at least {float}")]
fn demand_at_least(w: &mut W, min: f64) {
    assert!(w.demand >= min, "demand {}", w.demand);
}

#[then(expr = "the hour {int} is {string}")]
fn hour_band(_w: &mut W, hour: u32, band: String) {
    assert_eq!(Hour::of(hour).name(), band);
}

#[given(expr = "the governor is at {string}")]
fn governor_at(w: &mut W, name: String) {
    w.governor = Some(Governor::new(tier(&name), 0.0));
}

fn governor(w: &mut W) -> &mut Governor {
    w.governor.as_mut().expect("a governor")
}

#[when(expr = "the score is {float} at {float} s")]
fn score_at(w: &mut W, score: f64, now: f64) {
    w.switched = governor(w).update(score, now, None);
}

#[when(expr = "the score is {float} at {float} s on battery")]
fn score_battery(w: &mut W, score: f64, now: f64) {
    w.switched = governor(w).update(score, now, Some(Tier::Balanced));
}

#[when(expr = "{string} is forced at {float} s")]
fn forced(w: &mut W, name: String, now: f64) {
    w.switched = governor(w).force(tier(&name), now);
}

#[then(expr = "the governor keeps {string}")]
fn keeps(w: &mut W, name: String) {
    assert_eq!(w.switched, None);
    assert_eq!(governor(w).tier, tier(&name));
}

#[then(expr = "the governor switches to {string}")]
fn switches(w: &mut W, name: String) {
    assert_eq!(w.switched, Some(tier(&name)));
}

#[then(expr = "{string} with form factor {int} counts as {word}")]
fn counts_as(_w: &mut W, name: String, form: u32, kind: String) {
    assert_eq!(guess_headphones(&name, Some(form)), kind == "headphones");
}

#[given(expr = "I said {string} is {string}")]
fn said(w: &mut W, device: String, kind: String) {
    w.outputs.insert(device, OutputKind::parse(&kind).expect("output kind"));
}

#[then(expr = "{string} with form factor {int} counts as headphones, not guessed")]
fn told_headphones(w: &mut W, device: String, form: u32) {
    assert_eq!(classify(&w.outputs, &device, Some(form)), (true, false));
}

#[when(expr = "the speaker peak is {float}")]
fn peak_is(w: &mut W, peak: f64) {
    w.level.add(peak);
}

#[when(expr = "the speaker peak is {float} for {int} polls")]
fn peaks(w: &mut W, peak: f64, polls: u32) {
    (0..polls).for_each(|_| w.level.add(peak));
}

#[then(expr = "the audio situation is {string}")]
fn audio_situation(w: &mut W, name: String) {
    assert_eq!(situation(false, w.level.playing()).name(), name);
}

#[when(expr = "{int} GB are free at {float} s")]
fn free_at(w: &mut W, gb: u64, now: f64) {
    w.warning = w.disk.check(now, gb * GB);
}

#[when("free space shrinks by 1 GB per minute from 500 GB for 30 minutes")]
fn slow_drop(w: &mut W) {
    for minute in 0..30u64 {
        w.ever_warned |= w.disk.check(minute as f64 * 60.0, (500 - minute) * GB).is_some();
    }
}

#[then("there is no disk warning")]
fn no_warning(w: &mut W) {
    assert_eq!(w.warning, None);
}

#[then("there was never a disk warning")]
fn never_warned(w: &mut W) {
    assert!(!w.ever_warned);
}

#[then(expr = "the disk warning says {string}")]
fn warning_says(w: &mut W, text: String) {
    let warning = w.warning.as_deref().unwrap_or_default();
    assert!(warning.contains(&text), "{warning:?}");
}
