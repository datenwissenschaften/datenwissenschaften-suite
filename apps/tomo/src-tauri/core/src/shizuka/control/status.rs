//! The status the pop-up and `GET /status` show, with the Python Shizuka's field names.

use super::Controller;
use serde_json::{json, Value};

impl Controller {
    pub fn status(&self) -> Value {
        let (r, ctx) = (self.last.as_ref(), self.ctx.as_ref());
        let telemetry = r.and_then(|r| r.telemetry.as_ref());
        json!({
            "mode": self.settings.mode,
            "tier": self.tier,
            "held": self.hold.is_some_and(|(_, until)| r.is_some_and(|r| r.now < until)),
            "score": (self.score * 100.0).round() / 100.0,
            "load": self.fast.value.round(),
            "load_avg": self.slow.value.round(),
            "audio": ctx.map(|c| c.audio),
            "device": r.and_then(|r| r.device.clone()),
            "app": ctx.map(|c| c.app.clone()),
            "headphones": self.headphones,
            "playing": self.level.playing(),
            "output_guessed": self.guessed,
            "call": r.is_some_and(|r| r.in_call),
            "fullscreen": r.and_then(|r| r.fullscreen),
            "ac": r.is_none_or(|r| r.on_ac),
            "fan": telemetry.and_then(|t| t.cpu_fan),
            "gpu_fan": telemetry.and_then(|t| t.gpu_fan),
            "temp": telemetry.and_then(|t| t.temp),
            "bridge": telemetry.is_some(),
            "bias": ctx.map(|c| self.model.explain(c)),
            "learned": self.model.top_biases(6),
            "ask": self.settings.ask,
        })
    }
}
