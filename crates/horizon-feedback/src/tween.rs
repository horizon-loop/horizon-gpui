//! CSS-style value transitions for stateless components (web `transition: width 260ms var(--hz-ease-out)`).
//!
//! The last target and when it changed live in keyed element state. While a transition runs the component asks for
//! the next frame (`Window::request_animation_frame`, which re-renders the view that owns it); when it ends nothing
//! is requested. The first render and reduced motion snap to the target.

use crate::easing;
use gpui::{App, ElementId, Window};
use horizon_core::motion;
use std::time::{Duration, Instant};

/// Web `260ms var(--hz-ease-out)`.
pub(crate) const DURATION: Duration = Duration::from_millis(260);

struct Tween {
    from: f32,
    to: f32,
    start: Instant,
}

impl Tween {
    fn at(&self, now: Instant) -> (f32, bool) {
        let t = now.saturating_duration_since(self.start).as_secs_f32() / DURATION.as_secs_f32();
        if t >= 1. { (self.to, false) } else { (self.from + (self.to - self.from) * easing::hz_ease_out(t), true) }
    }
}

/// The value to paint this frame for a property transitioning to `target`.
pub(crate) fn value(id: impl Into<ElementId>, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    let state = window.use_keyed_state(id, cx, |_, _| Tween { from: target, to: target, start: Instant::now() });
    let now = Instant::now();
    let reduced = motion::reduced(cx);
    let (current, running) = state.read(cx).at(now);
    if state.read(cx).to != target {
        let from = if reduced { target } else { current };
        state.update(cx, |tween, _| *tween = Tween { from, to: target, start: now });
        if reduced {
            return target;
        }
        window.request_animation_frame();
        return from;
    }
    if running {
        window.request_animation_frame();
    }
    current
}
