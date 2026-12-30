//! Hardware-only Windows Genie overlay. Coordinates are physical virtual-desktop pixels.
//! See README.md for the first-frame contract, cache lifetime and Windows smoke test.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod runtime;
#[cfg(windows)]
pub use runtime::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[cfg(any(windows, test))]
impl PxRect {
    pub(crate) fn valid(self, min: i32) -> bool {
        (min..=16384).contains(&self.w) && (min..=16384).contains(&self.h) && self.x.checked_add(self.w).is_some() && self.y.checked_add(self.h).is_some()
    }

    fn canvas(self, dst: Self) -> Option<Self> {
        if !self.valid(1) || !dst.valid(4) {
            return None;
        }
        let x = self.x.min(dst.x).checked_sub(2)?;
        let y = self.y.min(dst.y).checked_sub(2)?;
        let right = (self.x + self.w).max(dst.x + dst.w).checked_add(2)?;
        let bottom = (self.y + self.h).max(dst.y + dst.h).checked_add(2)?;
        let out = Self { x, y, w: right.checked_sub(x)?, h: bottom.checked_sub(y)? };
        // Limit the cost of two full-size swap buffers, also for separated monitors.
        (out.valid(1) && i64::from(out.w) * i64::from(out.h) <= 40_000_000).then_some(out)
    }

    fn local(self, canvas: Self, sideways: bool) -> [f32; 4] {
        let (x, y) = (self.x - canvas.x, self.y - canvas.y);
        let rect = if sideways { [y, x, y + self.h, x + self.w] } else { [x, y, x + self.w, y + self.h] };
        rect.map(|v| v as f32)
    }

    // Default to the vertical effect. Use the horizontal variant for a side dock.
    fn sideways(self, d: Self) -> bool {
        let cx = i64::from(d.x) * 2 + i64::from(d.w);
        let cy = i64::from(d.y) * 2 + i64::from(d.h);
        let dx = (cx - 2 * i64::from(self.x) - i64::from(self.w)).abs();
        let dy = (cy - 2 * i64::from(self.y) - i64::from(self.h)).abs();
        dx >= i64::from(self.w) && dx * i64::from(self.h) > dy * i64::from(self.w)
    }
}

#[cfg(any(windows, test))]
const DURATION: Duration = Duration::from_millis(380);

#[cfg(any(windows, test))]
fn progress(from: f32, reverse: bool, elapsed: Duration) -> f32 {
    let step = elapsed.as_secs_f32() / DURATION.as_secs_f32();
    (from + if reverse { -step } else { step }).clamp(0.0, 1.0)
}

fn seen() -> &'static Mutex<HashMap<isize, Instant>> {
    static SEEN: OnceLock<Mutex<HashMap<isize, Instant>>> = OnceLock::new();
    SEEN.get_or_init(Default::default)
}

pub fn allow_once(h: isize, window: Duration) -> bool {
    let mut map = seen().lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if map.get(&h).is_some_and(|t| now.duration_since(*t) < window) {
        return false;
    }
    map.retain(|_, t| now.duration_since(*t) < Duration::from_secs(2).max(window));
    map.insert(h, now);
    true
}

pub fn suppress(h: isize) {
    seen().lock().unwrap_or_else(|e| e.into_inner()).insert(h, Instant::now());
}

#[cfg(test)]
mod tests {
    use super::*;
    const WINDOW: PxRect = PxRect { x: -1800, y: -950, w: 1200, h: 800 };
    const DOCK: PxRect = PxRect { x: -1400, y: -120, w: 40, h: 40 };

    #[test]
    fn negative_monitor_coordinates_stay_physical() {
        let c = WINDOW.canvas(DOCK).unwrap();
        assert_eq!(c, PxRect { x: -1802, y: -952, w: 1204, h: 874 });
        assert_eq!(WINDOW.local(c, false), [2., 2., 1202., 802.]);
        assert_eq!(DOCK.local(c, false), [402., 832., 442., 872.]);
    }

    #[test]
    fn dock_direction_is_relative() {
        assert!(!WINDOW.sideways(DOCK));
        assert!(!WINDOW.sideways(PxRect { y: -1020, ..DOCK }));
        for x in [-1900, -500] {
            let side = PxRect { x, y: -580, ..DOCK };
            assert!(WINDOW.sideways(side));
            let local = WINDOW.local(WINDOW.canvas(side).unwrap(), true);
            assert_eq!(local[2] - local[0], 800.);
            assert_eq!(local[3] - local[1], 1200.);
        }
    }

    #[test]
    fn invalid_bounds_fail_before_allocation() {
        for bad in [PxRect { x: i32::MAX, ..DOCK }, PxRect { y: i32::MIN, ..DOCK }, PxRect { w: 0, ..DOCK }, PxRect { h: 3, ..DOCK }, PxRect { x: 50_000, ..DOCK }, PxRect { x: 8000, y: 8000, ..DOCK }]
        {
            assert!(WINDOW.canvas(bad).is_none());
        }
    }

    #[test]
    fn reverse_uses_the_last_rendered_position() {
        let p = progress(0., false, Duration::from_millis(190));
        assert_eq!(p, 0.5);
        assert_eq!(progress(p, true, Duration::ZERO), p);
        assert_eq!(progress(p, true, Duration::from_secs(1)), 0.);
        assert_eq!(progress(p, false, Duration::from_secs(1)), 1.);
    }

    #[test]
    fn debounce_is_per_window() {
        suppress(444);
        assert!(!allow_once(444, Duration::from_secs(1)));
        assert!(allow_once(555, Duration::from_secs(1)));
        assert!(allow_once(444, Duration::ZERO));
    }
}
