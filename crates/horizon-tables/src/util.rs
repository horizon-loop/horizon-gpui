//! Pieces every table shares: the web utilities (`hz-tabular`, `hz-hairline-b`), roving keyboard moves over rows
//! (web `lib/useRoving`) and the gliding sunken highlight (web `lib/useGlide`) of TrackList and Tree.

use gpui::{BoxShadow, FontFeatures, Hsla, px};
use std::sync::{Arc, LazyLock};
use std::time::Instant;

static TABULAR: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

/// Web `hz-tabular` (`font-variant-numeric: tabular-nums`): the OpenType `tnum` feature.
pub(crate) fn tabular() -> FontFeatures {
    TABULAR.clone()
}

/// Web `hz-hairline-b` (`box-shadow: inset 0 -1px 0 line`): an inset shadow on the row itself, no layout, no element.
pub(crate) fn hairline_bottom(color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(-1.), color).inset()
}

/// The row a roving key moves to from `current` over `count` rows (web `useRoving`): Down/Up step to the next enabled
/// row and stop at the ends, Home/End jump to the first/last enabled row. `None` when `key` is not a move or no row
/// is enabled. From no current row, Down and Up land on the first enabled row.
pub(crate) fn roving(key: &str, current: Option<usize>, count: usize, disabled: impl Fn(usize) -> bool) -> Option<usize> {
    let first = || (0..count).find(|&i| !disabled(i));
    let last = || (0..count).rev().find(|&i| !disabled(i));
    match key {
        "down" => match current {
            Some(at) => (at + 1..count).find(|&i| !disabled(i)).or(Some(at)),
            None => first(),
        },
        "up" => match current {
            Some(at) => (0..at).rev().find(|&i| !disabled(i)).or(Some(at)),
            None => first(),
        },
        "home" => first(),
        "end" => last(),
        _ => None,
    }
}

/// One sunken highlight that glides to the hovered (or keyboard-focused) row over `dur-2`, ease-out; a hidden
/// highlight appears in place, only a visible one glides (web `useGlide`). Positions are row tops in px.
#[derive(Default)]
pub(crate) struct Glide {
    row: Option<usize>,
    from: f32,
    to: f32,
    start: Option<Instant>,
    /// Seconds.
    duration: f32,
}

impl Glide {
    /// Moves to `row` (top `top` px); `None` hides. Returns whether anything changed (the owner notifies).
    pub(crate) fn set(&mut self, row: Option<(usize, f32)>, duration: Option<f32>) -> bool {
        match row {
            None if self.row.is_none() => false,
            None => {
                self.row = None;
                self.start = None;
                true
            }
            Some((index, top)) if self.row == Some(index) && self.to == top => false,
            Some((index, top)) => {
                match (self.row, duration) {
                    (Some(_), Some(duration)) if duration > 0. => {
                        self.from = self.top().0.unwrap_or(top);
                        self.start = Some(Instant::now());
                        self.duration = duration;
                    }
                    _ => {
                        self.from = top;
                        self.start = None;
                    }
                }
                self.row = Some(index);
                self.to = top;
                true
            }
        }
    }

    /// The highlight's top now, and whether it is still moving (the owner requests another frame then).
    pub(crate) fn top(&self) -> (Option<f32>, bool) {
        if self.row.is_none() {
            return (None, false);
        }
        let Some(start) = self.start else { return (Some(self.to), false) };
        let t = (start.elapsed().as_secs_f32() / self.duration).min(1.);
        let eased = 1. - (1. - t).powi(3);
        (Some(self.from + (self.to - self.from) * eased), t < 1.)
    }

    /// Call after rendering a resting frame: forgets the finished glide so `top` stops reading the clock.
    pub(crate) fn settle(&mut self) {
        if self.top().1 {
            return;
        }
        self.start = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roving_clamps_and_skips_disabled() {
        let disabled = |i: usize| i == 1;
        assert_eq!(roving("down", Some(0), 4, disabled), Some(2));
        assert_eq!(roving("down", Some(3), 4, disabled), Some(3));
        assert_eq!(roving("up", Some(2), 4, disabled), Some(0));
        assert_eq!(roving("up", Some(0), 4, disabled), Some(0));
        assert_eq!(roving("home", Some(3), 4, |i| i == 0), Some(1));
        assert_eq!(roving("end", None, 4, |i| i == 3), Some(2));
        assert_eq!(roving("down", None, 4, disabled), Some(0));
        assert_eq!(roving("enter", Some(0), 4, disabled), None);
    }

    #[test]
    fn glide_appears_in_place_then_glides() {
        let mut glide = Glide::default();
        assert!(glide.set(Some((2, 72.)), Some(0.18)));
        assert_eq!(glide.top(), (Some(72.), false));
        assert!(glide.set(Some((3, 108.)), Some(0.18)));
        assert!(glide.top().1, "a visible highlight glides");
        assert!(!glide.set(Some((3, 108.)), Some(0.18)));
        assert!(glide.set(None, Some(0.18)));
        assert_eq!(glide.top(), (None, false));
        assert!(glide.set(Some((0, 0.)), None));
        assert_eq!(glide.top(), (Some(0.), false));
    }
}
