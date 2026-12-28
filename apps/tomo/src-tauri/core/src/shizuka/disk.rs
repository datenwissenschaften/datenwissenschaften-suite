//! The disk alarm for C:. Once a runaway copy in WSL wrote 499 GB in four minutes; Shizuka now
//! warns (it never deletes anything) when free space gets low or drops fast.

use std::collections::{HashMap, VecDeque};
use suite_i18n::tr;

pub const GB: u64 = 1024 * 1024 * 1024;
const LOW_FREE: u64 = 30 * GB;
const FAST_DROP: u64 = 20 * GB;
/// The fast drop is measured over this many seconds.
const WINDOW: f64 = 300.0;
/// The same warning again at most every 30 min.
const REPEAT: f64 = 1800.0;

#[derive(Debug, Default)]
pub struct DiskWatch {
    samples: VecDeque<(f64, u64)>,
    warned: HashMap<&'static str, f64>,
}

impl DiskWatch {
    /// A warning text, or `None`, given the free bytes at `now`.
    pub fn check(&mut self, now: f64, free: u64) -> Option<String> {
        self.samples.push_back((now, free));
        while self.samples.front().is_some_and(|(t, _)| now - t > WINDOW) {
            self.samples.pop_front();
        }
        let drop = self.samples.iter().map(|(_, f)| *f).max().unwrap_or(free) - free;
        let gb = |bytes: u64| format!("{:.0}", bytes as f64 / GB as f64);
        let (kind, text) = if drop >= FAST_DROP {
            let text = tr!(
                "C: lost {lost} GB in the last few minutes, {left} GB left. Something is filling the disk (in WSL: check ~ and the size of ext4.vhdx).",
                lost = gb(drop),
                left = gb(free)
            );
            ("fast", text)
        } else if free < LOW_FREE {
            ("low", tr!("Only {free} GB free on C:.", free = gb(free)))
        } else {
            return None;
        };
        if self.warned.get(kind).is_some_and(|t| now - t < REPEAT) {
            return None;
        }
        self.warned.insert(kind, now);
        Some(text)
    }
}
