//! Fn+F or the Windows power slider changed the tier behind Shizuka's back.

use super::{Controller, Effects, Reading, OVERRIDE_HOLD};
use crate::shizuka::mode::Mode;
use crate::shizuka::tier::Tier;

/// The bridge applies a request within a few seconds; only a difference that lasts longer counts.
const BRIDGE_SETTLE: f64 = 10.0;

impl Controller {
    pub(super) fn detect_manual_change(&mut self, r: &Reading, fx: &mut Effects) {
        let Some(applied) = self.applied else { return };
        let mut external = r.overlay.filter(|&o| o != applied);
        if let Some(t) = &r.telemetry {
            let policy = t.policy.and_then(Tier::from_fan_policy).filter(|&p| p != applied);
            let settled = r.now - self.governor.changed_at > BRIDGE_SETTLE && t.applied == Some(i64::from(applied.fan_policy()));
            if settled && policy.is_some() {
                external = policy;
            }
        }
        let Some(external) = external else { return };
        if self.settings.mode == Mode::Auto && self.ctx.is_some() {
            let auto = self.governor.tier;
            self.learn_override(r.now, "manual", auto, external, fx);
            self.hold = Some((external, r.now + OVERRIDE_HOLD));
        } else {
            self.settings.mode = Mode::of(external);
            fx.save_settings = true;
        }
        // Accept the new state as Shizuka's own so it is not "detected" again.
        (self.applied, fx.apply) = (Some(external), Some(external));
        self.governor.force(external, r.now);
    }

    /// Learns that the user wanted `chosen` where Auto picked `auto`, and logs it.
    pub(super) fn learn_override(&mut self, now: f64, kind: &'static str, auto: Tier, chosen: Tier, fx: &mut Effects) {
        let Some(ctx) = self.ctx.clone() else { return };
        self.model.override_tier(&ctx, auto, chosen);
        fx.log.push(self.entry(now, kind, chosen, Some(auto)));
        fx.save_model = true;
    }
}
