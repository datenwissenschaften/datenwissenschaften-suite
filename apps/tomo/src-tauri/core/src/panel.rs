//! Where the Klaus panel docks: the top of the work area of the monitor under the mouse.

use crate::ichi::Rect;

/// The panel's share of the work area's height.
const HEIGHT: f64 = 0.55;

pub fn dock(work: Rect) -> Rect {
    let height = (f64::from(work.height()) * HEIGHT).round() as i32;
    Rect {
        bottom: work.top + height,
        ..work
    }
}
