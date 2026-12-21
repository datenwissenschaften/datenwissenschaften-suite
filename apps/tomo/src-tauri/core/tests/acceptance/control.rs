//! Steps for Shizuka's control loop.

use crate::{tier, W};
use cucumber::{given, when};
use tomo_core::shizuka::context::Hour;
use tomo_core::shizuka::control::{Command, Controller, Effects, Reading, Telemetry};
use tomo_core::shizuka::learning::FeedbackKind;
use tomo_core::shizuka::mode::Mode;
use tomo_core::shizuka::model::Model;
use tomo_core::shizuka::settings::ShizukaSettings;

const DEVICE: &str = "Speakers (Sound Blaster G3)";

fn mode(name: &str) -> Mode {
    Mode::parse(name).unwrap_or_else(|| panic!("no mode {name}"))
}

fn reading(w: &W, now: f64) -> Reading {
    Reading {
        now,
        dt: w.last_now.map_or(2.0, |last| now - last),
        load: 5.0,
        device: Some(DEVICE.into()),
        form_factor: Some(1),
        peak: 0.0,
        in_call: false,
        app: Some("code.exe".into()),
        hour: Hour::Day,
        on_ac: true,
        fullscreen: None,
        idle: 0.0,
        overlay: None,
        telemetry: None,
    }
}

fn record(w: &mut W, fx: Effects) {
    w.settings_saved |= fx.save_settings;
    w.model_saved |= fx.save_model;
    w.log.extend(fx.log.iter().cloned());
    w.fx = fx;
}

fn tick(w: &mut W, r: Reading) {
    w.last_now = Some(r.now);
    let fx = w.ctl.as_mut().expect("Shizuka runs").tick(&r);
    record(w, fx);
}

fn command(w: &mut W, cmd: Command, now: f64) {
    let fx = w.ctl.as_mut().expect("Shizuka runs").command(cmd, now);
    record(w, fx);
}

#[given(expr = "Shizuka in mode {string} started at {float} s")]
fn running(w: &mut W, name: String, at: f64) {
    let settings = ShizukaSettings {
        mode: mode(&name),
        ..ShizukaSettings::from_json(None)
    };
    w.ctl = Some(Controller::new(settings, Model::default(), at));
}

#[when(expr = "a tick runs at {float} s")]
fn a_tick(w: &mut W, now: f64) {
    tick(w, reading(w, now));
}

#[when(expr = "a tick runs at {float} s on battery")]
fn on_battery(w: &mut W, now: f64) {
    tick(
        w,
        Reading {
            on_ac: false,
            ..reading(w, now)
        },
    );
}

#[when(expr = "a tick runs at {float} s during a call")]
fn in_call(w: &mut W, now: f64) {
    tick(
        w,
        Reading {
            in_call: true,
            ..reading(w, now)
        },
    );
}

#[when(expr = "a tick runs at {float} s while the bridge reports fan profile {int} after applying {int}")]
fn bridge_reports(w: &mut W, now: f64, policy: i64, applied: i64) {
    let telemetry = Telemetry {
        policy: Some(policy),
        applied: Some(applied),
        ..Telemetry::default()
    };
    tick(
        w,
        Reading {
            telemetry: Some(telemetry),
            ..reading(w, now)
        },
    );
}

#[when(expr = "a tick runs at {float} s while Windows is in {string} mode")]
fn windows_mode(w: &mut W, now: f64, name: String) {
    tick(
        w,
        Reading {
            overlay: Some(tier(&name)),
            ..reading(w, now)
        },
    );
}

#[when(expr = "ticks run every 2 s from {float} s to {float} s")]
fn ticks(w: &mut W, from: f64, to: f64) {
    let mut now = from;
    while now <= to {
        tick(w, reading(w, now));
        now += 2.0;
    }
}

#[when(expr = "I send {string} at {float} s")]
fn send(w: &mut W, name: String, now: f64) {
    command(w, Command::Feedback(FeedbackKind::parse(&name).expect("feedback")), now);
}

#[when(expr = "I choose mode {string} at {float} s")]
fn choose(w: &mut W, name: String, now: f64) {
    command(w, Command::Mode(mode(&name)), now);
}

#[when(expr = "I cycle the mode {int} times")]
fn cycle(w: &mut W, times: u32) {
    for _ in 0..times {
        command(w, Command::Cycle, 0.0);
        let mode = w.ctl.as_ref().expect("Shizuka runs").settings.mode;
        w.modes.push(mode);
    }
}

#[when(expr = "I say the output is {string} at {float} s")]
fn say_output(w: &mut W, kind: String, now: f64) {
    let kind = tomo_core::shizuka::audio::OutputKind::parse(&kind).expect("output kind");
    command(w, Command::Output(kind), now);
}
