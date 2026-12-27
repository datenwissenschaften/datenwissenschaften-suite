//! Steps for Tomo's and Shizuka's settings and the panel's place.

use crate::{list, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use std::sync::Mutex;
use std::time::Duration;
use tomo_core::ichi::Rect;
use tomo_core::panel::{dock, get_or_build};
use tomo_core::settings::Settings;
use tomo_core::shizuka::audio::OutputKind;
use tomo_core::shizuka::settings::ShizukaSettings;

fn tomo(w: &W) -> Settings {
    w.tomo.clone().expect("settings read").unwrap_or_default()
}

#[given("there is no Tomo settings file")]
fn no_file(w: &mut W) {
    w.tomo = Some(Settings::from_json(None));
}

#[given("the Tomo settings:")]
fn tomo_settings(w: &mut W, step: &Step) {
    w.tomo = Some(Settings::from_json(step.docstring.as_deref()));
}

#[then(expr = "the sections {string} are off")]
fn sections_off(w: &mut W, names: String) {
    let s = tomo(w);
    assert!(list(&names).iter().all(|n| !s.is_on(n)));
}

#[then(expr = "the section {string} is on")]
fn section_on(w: &mut W, name: String) {
    assert!(tomo(w).is_on(&name));
}

#[then(expr = "the settings are refused with {string}")]
fn refused(w: &mut W, text: String) {
    let err = w.tomo.clone().expect("settings read").expect_err("refused");
    assert!(err.contains(&text), "{err}");
}

#[when(expr = "I switch {string} on and save")]
fn switch_on(w: &mut W, name: String) {
    let mut s = tomo(w);
    s.set(&name, true).expect("a section");
    w.tomo = Some(Ok(s));
}

#[then(expr = "the section {string} is on after loading again")]
fn on_after_load(w: &mut W, name: String) {
    let text = tomo(w).to_json();
    assert!(Settings::from_json(Some(&text)).expect("valid").is_on(&name));
}

#[given("the Shizuka settings:")]
fn shizuka_settings(w: &mut W, step: &Step) {
    w.shizuka_settings = Some(ShizukaSettings::from_json(step.docstring.as_deref()));
}

fn shizuka(w: &W) -> &ShizukaSettings {
    w.shizuka_settings.as_ref().expect("Shizuka settings")
}

#[then(expr = "the Shizuka mode is {string}")]
fn shizuka_mode(w: &mut W, name: String) {
    assert_eq!(serde_json::to_value(shizuka(w).mode).expect("json"), name.as_str());
}

#[then("questions are off")]
fn questions_off(w: &mut W) {
    assert!(!shizuka(w).ask);
}

#[then("questions are on")]
fn questions_on(w: &mut W) {
    assert!(shizuka(w).ask);
}

#[then(expr = "only {string} is remembered as {string}")]
fn only_remembered(w: &mut W, device: String, kind: String) {
    let outputs = &shizuka(w).outputs;
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs.get(&device).copied(), OutputKind::parse(&kind));
}

#[then(expr = "a work area at {int}, {int} sized {int} x {int} docks the panel at {int}, {int} sized {int} x {int}")]
#[allow(clippy::too_many_arguments)]
fn docks(_w: &mut W, x: i32, y: i32, wd: i32, h: i32, px: i32, py: i32, pw: i32, ph: i32) {
    let work = Rect {
        left: x,
        top: y,
        right: x + wd,
        bottom: y + h,
    };
    assert_eq!(
        dock(work),
        Rect {
            left: px,
            top: py,
            right: px + pw,
            bottom: py + ph
        }
    );
}

#[given(expr = "building the Kumo panel takes {int} ms")]
fn panel_build_time(w: &mut W, ms: u64) {
    w.panel_build_ms = ms;
}

/// Like Tauri: the label is looked up first, the window is registered only once it is built.
#[when("the hotkey and the tray open the Kumo panel at the same time")]
fn panel_opened_twice(w: &mut W) {
    let (once, built) = (Mutex::new(()), Mutex::new(0u32));
    let ms = w.panel_build_ms;
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                let _ = get_or_build(
                    &once,
                    || (*built.lock().unwrap() > 0).then_some(()),
                    || {
                        std::thread::sleep(Duration::from_millis(ms));
                        *built.lock().unwrap() += 1;
                        Ok::<_, ()>(())
                    },
                );
            });
        }
    });
    w.panel_windows = built.into_inner().unwrap();
}

#[then(expr = "there is {int} Kumo panel window")]
fn panel_windows(w: &mut W, n: u32) {
    assert_eq!(w.panel_windows, n);
}

#[then(regex = r"^Fumi runs every (\d+) minutes, (moving no mail|moving mail) and (forwarding no invoices|forwarding invoices)$")]
fn fumi_settings(w: &mut W, minutes: u32, sort: String, forward: String) {
    let f = tomo(w).fumi;
    assert_eq!(
        (f.interval_minutes, f.sort_mail, f.forward_invoices),
        (minutes, sort == "moving mail", forward == "forwarding invoices")
    );
}
