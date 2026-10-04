//! Crate-private motion helpers: the web easing curves and a retained transition between two values.
//!
//! Every navigation animation is short and starts from user input (a disclosure opening, a tab indicator gliding),
//! so it runs in the owning view: [`Transition::progress`] requests the next frame only while the transition runs
//! and nothing once it settles (0 idle frames), and none at all under reduced motion.

use gpui::{App, Window};
use horizon_core::motion;
use std::time::Instant;

/// CSS `cubic-bezier(x1, y1, x2, y2)` at progress `x` in `0..=1` (bisection on the x curve: robust and cheap).
pub(crate) fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let curve = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if curve(x1, x2, mid) < x { lo = mid } else { hi = mid }
    }
    curve(y1, y2, (lo + hi) / 2.)
}

/// Web `--hz-ease-out`: `cubic-bezier(0.23, 1, 0.32, 1)`.
pub(crate) fn ease_out(x: f32) -> f32 {
    cubic_bezier(0.23, 1., 0.32, 1., x)
}

/// A value easing from where it was towards `target` over `seconds` (`--hz-ease-out`), retained across frames.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Transition {
    from: f32,
    to: f32,
    start: Option<Instant>,
    seconds: f32,
}

impl Transition {
    pub(crate) fn settled(value: f32) -> Self {
        Transition { from: value, to: value, start: None, seconds: 0. }
    }

    /// The value at `now`.
    pub(crate) fn value_at(&self, now: Instant) -> f32 {
        match self.start {
            None => self.to,
            Some(start) => {
                let t = if self.seconds <= 0. { 1. } else { (now - start).as_secs_f32() / self.seconds };
                self.from + (self.to - self.from) * ease_out(t.min(1.))
            }
        }
    }

    /// Retargets to `to`: starts from the current value, or jumps when `animate` is false.
    pub(crate) fn set(&mut self, to: f32, seconds: f32, animate: bool, now: Instant) {
        if to == self.to {
            return;
        }
        if animate {
            self.from = self.value_at(now);
            self.start = Some(now);
            self.seconds = seconds;
        } else {
            self.from = to;
            self.start = None;
        }
        self.to = to;
    }

    /// The value now; requests the next frame while running and settles (forgets the clock) once done.
    pub(crate) fn progress(&mut self, window: &mut Window, now: Instant) -> f32 {
        let value = self.value_at(now);
        match self.start {
            Some(start) if (now - start).as_secs_f32() < self.seconds => {
                window.request_animation_frame();
                value
            }
            _ => {
                self.start = None;
                self.from = self.to;
                self.to
            }
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.start.is_some()
    }
}

/// Whether transitions may animate now (theme option and platform setting).
pub(crate) fn animate(cx: &App) -> bool {
    !motion::reduced(cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_matches_css_endpoints_and_is_monotonic() {
        assert_eq!(ease_out(0.), 0.);
        assert_eq!(ease_out(1.), 1.);
        let mut last = 0.;
        for i in 1..100 {
            let v = ease_out(i as f32 / 100.);
            assert!(v >= last);
            last = v;
        }
        // cubic-bezier(0.23, 1, 0.32, 1) is well past half way at 25%.
        assert!(ease_out(0.25) > 0.7);
    }
}
