//! Draws the tray icon's state onto the app icon: a dot for Shizuka's tier, a badge for a muted mic,
//! a white dot for a waiting update.

use tauri::image::Image;
use tomo_core::shizuka::tier::Tier;

const BASE: &[u8] = include_bytes!("../icons/32x32.png");
const RED: [u8; 3] = [0xff, 0x0d, 0x35];
const WHITE: [u8; 3] = [0xf2, 0xf2, 0xed];
const DARK: [u8; 3] = [0x0b, 0x0d, 0x0f];

fn tier_color(tier: Tier) -> [u8; 3] {
    match tier {
        Tier::Quiet => [0x5a, 0xd1, 0xa0],
        Tier::Balanced => [0x6f, 0xa8, 0xff],
        Tier::Performance => [0xff, 0x9f, 0x5a],
    }
}

/// Blends `color` into the pixels covered by `inside(x, y)` (anti-aliased by 4x4 sampling).
fn paint(rgba: &mut [u8], size: u32, color: [u8; 3], inside: impl Fn(f32, f32) -> bool) {
    for y in 0..size {
        for x in 0..size {
            let hits = (0..16)
                .filter(|i| inside(x as f32 + (i % 4) as f32 / 4.0 + 0.125, y as f32 + (i / 4) as f32 / 4.0 + 0.125))
                .count();
            if hits == 0 {
                continue;
            }
            let (a, p) = (hits as f32 / 16.0, ((y * size + x) * 4) as usize);
            for c in 0..3 {
                rgba[p + c] = (f32::from(rgba[p + c]) * (1.0 - a) + f32::from(color[c]) * a) as u8;
            }
            rgba[p + 3] = rgba[p + 3].max((a * 255.0) as u8);
        }
    }
}

fn disc(cx: f32, cy: f32, r: f32) -> impl Fn(f32, f32) -> bool {
    move |x, y| (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

pub fn render(tier: Option<Tier>, muted: Option<bool>, waiting: bool) -> Image<'static> {
    let base = Image::from_bytes(BASE).expect("the bundled icon is a PNG");
    let (size, mut rgba) = (base.width(), base.rgba().to_vec());
    let s = size as f32;
    if let Some(tier) = tier {
        paint(&mut rgba, size, DARK, disc(s - 7.0, s - 7.0, 7.0));
        paint(&mut rgba, size, tier_color(tier), disc(s - 7.0, s - 7.0, 5.5));
    }
    if muted == Some(true) {
        paint(&mut rgba, size, DARK, disc(s - 7.0, 7.0, 7.0));
        paint(&mut rgba, size, RED, disc(s - 7.0, 7.0, 5.5));
        paint(&mut rgba, size, WHITE, |x, y| (x - (s - 7.0)).abs() <= 3.5 && (y - 7.0).abs() <= 1.0);
    }
    if waiting {
        paint(&mut rgba, size, DARK, disc(7.0, 7.0, 7.0));
        paint(&mut rgba, size, WHITE, disc(7.0, 7.0, 5.5));
    }
    Image::new_owned(rgba, size, size)
}
