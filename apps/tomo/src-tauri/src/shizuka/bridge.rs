//! The admin bridge (`shizuka-bridge.ps1`, scheduled task "Shizuka bridge") is the only part with
//! admin rights. Tomo asks it for a fan profile through `fan-request.txt` and reads `telemetry.json`.

use super::store;
use std::path::PathBuf;
use tomo_core::shizuka::control::Telemetry;
use tomo_core::shizuka::tier::Tier;

/// Telemetry older than this means the bridge is not running.
const MAX_AGE: f64 = 20.0;

fn telemetry_file() -> PathBuf {
    let dir = std::env::var_os("ProgramData").map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from);
    dir.join("Shizuka").join("telemetry.json")
}

/// Asks the bridge for the tier's fan profile (a single digit, written atomically).
pub fn request(tier: Tier) -> std::io::Result<()> {
    store::write_atomic(&store::dir().join("fan-request.txt"), &tier.fan_policy().to_string())
}

pub fn telemetry(now: f64) -> Option<Telemetry> {
    let text = std::fs::read_to_string(telemetry_file()).ok()?;
    let data: Telemetry = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    (now - data.ts.unwrap_or(0.0) <= MAX_AGE).then_some(data)
}
