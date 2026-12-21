//! One pass of the loop: smooth the load, build the context, decide and apply.

use super::{Controller, Effects, Question, Reading};
use crate::shizuka::asking::AskTiming;
use crate::shizuka::audio::{classify, situation};
use crate::shizuka::context::Context;
use crate::shizuka::tier::{demand, tier_for, Tier};

/// An unanswered question is dropped after this long.
const QUESTION_TIMEOUT: f64 = 60.0;

impl Controller {
    pub fn tick(&mut self, r: &Reading) -> Effects {
        let mut fx = Effects::default();
        self.fast.add(r.load, r.dt);
        self.slow.add(r.load, r.dt);
        self.level.add(r.peak);
        (self.headphones, self.guessed) = r
            .device
            .as_deref()
            .map_or((false, true), |d| classify(&self.settings.outputs, d, r.form_factor));
        let app = r
            .app
            .clone()
            .or_else(|| self.ctx.as_ref().map(|c| c.app.clone()))
            .unwrap_or_else(|| "desktop".into());
        let audio = situation(self.headphones, self.level.playing());
        self.ctx = Some(Context {
            audio,
            app,
            hour: r.hour,
            on_ac: r.on_ac,
            fullscreen: r.fullscreen,
        });
        self.last = Some(r.clone());
        if self.last_ac != Some(r.on_ac) {
            // Windows keeps separate power modes for AC and battery: re-apply, don't "detect".
            (self.last_ac, self.applied) = (Some(r.on_ac), None);
        } else {
            self.detect_manual_change(r, &mut fx);
        }
        let tier = self.decide(r);
        if self.applied != Some(tier) {
            (self.applied, fx.apply) = (Some(tier), Some(tier));
        }
        self.tier = tier;
        self.maybe_ask(r, &mut fx);
        fx
    }

    fn decide(&mut self, r: &Reading) -> Tier {
        if let Some(tier) = self.settings.mode.fixed() {
            self.governor.force(tier, r.now);
            return tier;
        }
        if let Some((tier, _)) = self.hold.filter(|&(_, until)| r.now < until) {
            self.governor.force(tier, r.now);
            self.auto_tier(r.now, true); // keeps the score fresh for the pop-up
            return tier;
        }
        let tier = self.auto_tier(r.now, false);
        if r.in_call && tier == Tier::Quiet {
            // Quiet throttles the CPU enough to make calls crackle.
            self.governor.force(Tier::Balanced, r.now);
            return Tier::Balanced;
        }
        tier
    }

    /// The tier Auto wants now; `dry` only looks, without moving the governor.
    pub(super) fn auto_tier(&mut self, now: f64, dry: bool) -> Tier {
        let Some(ctx) = &self.ctx else { return self.governor.tier };
        let score = demand(self.fast.value, self.slow.value, ctx.fullscreen) + self.model.tolerance(ctx);
        self.score = score;
        let cap = (!ctx.on_ac).then_some(Tier::Balanced);
        if dry {
            return tier_for(score).min(cap.unwrap_or(Tier::Performance));
        }
        self.governor.update(score, now, cap).unwrap_or(self.governor.tier)
    }

    /// "How is it?" about the current tier and context.
    pub fn question(&self) -> Option<Question> {
        self.ctx.as_ref().map(|c| Question {
            tier: self.tier,
            app: c.app.clone(),
            audio: c.audio,
        })
    }

    fn maybe_ask(&mut self, r: &Reading, fx: &mut Effects) {
        let (Some(ctx), Some(question)) = (&self.ctx, self.question()) else { return };
        let timing = AskTiming {
            started: self.started,
            idle: r.idle,
            stable_for: r.now - self.governor.changed_at,
            enabled: self.settings.ask,
        };
        if self.settings.mode.fixed().is_none() && self.pending_question.is_none() && self.model.should_ask(r.now, ctx, timing) {
            self.model.asked(r.now);
            (self.pending_question, fx.save_model, fx.ask) = (Some(r.now), true, Some(question));
        }
        if self.pending_question.is_some_and(|t| r.now - t > QUESTION_TIMEOUT) {
            self.pending_question = None;
        }
    }
}
