//! Property: whatever feedback and overrides arrive, in whatever context, no bias leaves +-1.5
//! and a loaded model equals the saved one.

use proptest::prelude::*;
use tomo_core::shizuka::context::{AudioKind, Context, Hour};
use tomo_core::shizuka::learning::{FeedbackKind, BIAS_LIMIT};
use tomo_core::shizuka::model::Model;
use tomo_core::shizuka::tier::Tier;

const AUDIO: [AudioKind; 3] = [AudioKind::Headphones, AudioKind::Music, AudioKind::Silent];
const APPS: [&str; 4] = ["code.exe", "chrome.exe", "game.exe", "desktop"];
const FEEDBACK: [FeedbackKind; 3] = [FeedbackKind::TooLoud, FeedbackKind::Right, FeedbackKind::MorePower];

fn context(audio: usize, app: usize, night: bool) -> Context {
    Context {
        audio: AUDIO[audio],
        app: APPS[app].into(),
        hour: if night { Hour::Night } else { Hour::Day },
        on_ac: true,
        fullscreen: None,
    }
}

proptest! {
    #[test]
    fn biases_stay_within_the_limit(events in prop::collection::vec((0..3usize, 0..4usize, any::<bool>(), 0..12usize), 1..400)) {
        let mut model = Model::default();
        for (audio, app, night, op) in events {
            let ctx = context(audio, app, night);
            match op {
                0..=2 => model.feedback(&ctx, FEEDBACK[op]),
                _ => model.override_tier(&ctx, Tier::from_level(((op - 3) / 3) as i8), Tier::from_level(((op - 3) % 3) as i8)),
            }
        }
        prop_assert!(model.bias.values().flat_map(|t| t.values()).all(|v| v.abs() <= BIAS_LIMIT));
        prop_assert_eq!(Model::from_json(&model.to_json()).bias, model.bias);
    }
}
