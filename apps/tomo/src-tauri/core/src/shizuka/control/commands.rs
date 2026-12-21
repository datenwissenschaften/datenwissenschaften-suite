//! Commands from the pop-up, the tray and the status API.

use super::{Command, Controller, Effects, Entry, OVERRIDE_HOLD};
use crate::shizuka::audio::OutputKind;
use crate::shizuka::learning::FeedbackKind;
use crate::shizuka::mode::Mode;
use crate::shizuka::tier::Tier;

/// Scroll wheels fire many events per notch; feedback within this many seconds counts once.
const FEEDBACK_DEBOUNCE: f64 = 3.0;

impl Controller {
    pub fn command(&mut self, cmd: Command, now: f64) -> Effects {
        let mut fx = Effects::default();
        match cmd {
            Command::Mode(mode) => self.set_mode(mode, now, &mut fx),
            Command::Cycle => self.set_mode(self.settings.mode.cycle(), now, &mut fx),
            Command::Ask(on) => (self.settings.ask, fx.save_settings) = (on, true),
            Command::Output(kind) => {
                if let Some(device) = self.last.as_ref().and_then(|r| r.device.clone()) {
                    self.settings.outputs.insert(device, kind);
                    (self.headphones, self.guessed) = (kind == OutputKind::Headphones, false);
                    fx.save_settings = true;
                }
            }
            Command::Feedback(kind) => self.feedback(kind, now, &mut fx),
        }
        fx
    }

    fn set_mode(&mut self, mode: Mode, now: f64, fx: &mut Effects) {
        if let (Mode::Auto, Some(chosen)) = (self.settings.mode, mode.fixed()) {
            let auto = self.auto_tier(now, true);
            self.learn_override(now, "override", auto, chosen, fx);
        }
        (self.settings.mode, self.hold, fx.save_settings) = (mode, None, true);
    }

    fn feedback(&mut self, kind: FeedbackKind, now: f64, fx: &mut Effects) {
        if now - self.last_feedback < FEEDBACK_DEBOUNCE && kind != FeedbackKind::Right {
            return;
        }
        self.last_feedback = now;
        if let Some(ctx) = self.ctx.clone() {
            self.model.feedback(&ctx, kind);
            fx.log.push(self.entry(now, kind.name(), self.governor.tier, None));
            fx.save_model = true;
        }
        self.pending_question = None;
        let step = |tier: Tier| Tier::from_level(tier.level() + kind.step());
        match self.settings.mode.fixed() {
            // In a fixed mode, feedback simply moves one step.
            Some(tier) => (self.settings.mode, fx.save_settings) = (Mode::of(step(tier)), true),
            // In Auto it acts at once instead of waiting for the score to change.
            None if kind.step() != 0 => self.hold = Some((step(self.governor.tier), now + OVERRIDE_HOLD)),
            None => {}
        }
    }

    pub(super) fn entry(&self, now: f64, kind: &'static str, tier: Tier, auto: Option<Tier>) -> Entry {
        Entry {
            ts: now.round() as i64,
            kind,
            tier,
            auto,
            ctx: self.ctx.clone(),
            load: (self.slow.value * 10.0).round() / 10.0,
        }
    }
}
