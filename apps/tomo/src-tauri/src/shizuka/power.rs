//! The Windows power mode (the "overlay" behind Settings > Power mode), via undocumented powrprof calls.

use tomo_core::shizuka::tier::Tier;
use windows::core::GUID;

// raw-dylib: the import library leaves out these undocumented exports.
#[link(name = "powrprof", kind = "raw-dylib")]
extern "system" {
    fn PowerGetEffectiveOverlayScheme(overlay: *mut GUID) -> u32;
    fn PowerSetActiveOverlayScheme(overlay: GUID) -> u32;
}

fn guid(tier: Tier) -> GUID {
    match tier {
        Tier::Quiet => GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a), // Best power efficiency
        Tier::Balanced => GUID::zeroed(),                                       // Balanced
        Tier::Performance => GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238), // Best performance
    }
}

/// The current power mode, when it is one of the three Shizuka uses.
pub fn overlay() -> Option<Tier> {
    let mut current = GUID::zeroed();
    // SAFETY: a valid out-parameter.
    if unsafe { PowerGetEffectiveOverlayScheme(&mut current) } != 0 {
        return None;
    }
    [Tier::Quiet, Tier::Balanced, Tier::Performance].into_iter().find(|&t| guid(t) == current)
}

pub fn set_overlay(tier: Tier) -> bool {
    // SAFETY: the GUID is passed by value, as the function expects.
    unsafe { PowerSetActiveOverlayScheme(guid(tier)) == 0 }
}
