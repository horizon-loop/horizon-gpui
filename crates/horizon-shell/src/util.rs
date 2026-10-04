//! Pieces the shell components share: the web `CHIP` (title bar project/branch chips, the run configuration chip),
//! the `hz-hairline-*` inset lines, the ring pulse (`hz-animate-ring-pulse`) as an isolated animated view, roving
//! keys and the tabular-number font feature.

use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, Div, ElementId, FontFeatures, Hsla, IntoElement, ParentElement,
    Render, StyleRefinement, Styled, Window, div, point, px,
};
use horizon_core::motion;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// Web `CHIP` (`chip.ts`): `inline-flex h-7 items-center gap-2 rounded-full px-3 text-hz-base font-medium`, 14px
/// icons. The caller adds the id, colours, hover and the click.
pub(crate) fn chip(cx: &App) -> Div {
    let base = horizon_core::ActiveTheme::theme(cx).text.base;
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .px(px(12.))
        .rounded_full()
        .whitespace_nowrap()
        .text_size(px(base.size))
        .line_height(px(base.line_height))
        .font_weight(gpui::FontWeight::MEDIUM)
}

/// One italic line at its exact advance width (core's `exact_line` shapes upright): the box GPUI would ceil to whole
/// px keeps the fraction, so a row of tabs does not drift.
pub(crate) fn exact_italic(text: gpui::SharedString, size: f32, window: &mut Window) -> Div {
    let mut style = window.text_style();
    style.font_style = gpui::FontStyle::Italic;
    let run = style.to_run(text.len());
    let width = window.text_system().shape_line(text.clone(), px(size), &[run], None).width;
    div().flex_none().w(width).whitespace_nowrap().italic().child(text)
}

/// `hz-hairline-b` (`inset 0 -1px 0 line`): no layout, no element.
pub(crate) fn hairline_bottom(color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(-1.), color).inset()
}

/// `hz-hairline-t` (`inset 0 1px 0 line`).
pub(crate) fn hairline_top(color: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(1.), color).inset()
}

static TABULAR: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

/// Web `hz-tabular`: the OpenType `tnum` feature.
pub(crate) fn tabular() -> FontFeatures {
    TABULAR.clone()
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at progress `x` (bisection on the x curve).
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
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

/// Web `hz-ring-pulse`: 1.6 s, a ring spreading 0 → 6px.
const PULSE: Duration = Duration::from_millis(1600);
const SPREAD: f32 = 6.;

struct PulseView {
    color: Hsla,
    radius: f32,
}

impl Render for PulseView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (color, radius) = (self.color, self.radius);
        div().size_full().rounded(px(radius)).with_animation(
            "ring-pulse",
            Animation::new(PULSE).repeat(),
            move |ring, t| {
                let e = ease_out(t);
                ring.shadow(vec![BoxShadow {
                    color: color.opacity(0.45 * (1. - e)),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(SPREAD * e),
                    inset: false,
                }])
            },
        )
    }
}

/// Web `hz-animate-ring-pulse` over the parent box (which must be `relative`): a `color` ring spreading 6px and fading
/// out, forever, in its own isolated cached view (`absolute inset-0`), so its frames re-render only that view and its
/// ancestors. `None` under reduced motion or when `on` is false (no frames at all; the web ring ends transparent).
pub(crate) fn ring_pulse(
    id: ElementId,
    on: bool,
    color: Hsla,
    radius: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<gpui::AnyElement> {
    if !on || motion::reduced(cx) {
        return None;
    }
    let style = StyleRefinement::default().absolute().inset_0();
    Some(motion::isolated(id, style, window, cx, |_| PulseView { color, radius }, |view: &mut PulseView| {
        let changed = view.color != color || view.radius != radius;
        view.color = color;
        view.radius = radius;
        changed
    }))
}

/// A 2px engraved groove of `height` px (web `Groove` sized with a class, e.g. `h-4`): core's `Groove` is a fixed 24px.
pub(crate) fn groove(height: f32, cx: &App) -> Div {
    let [dark, light] = horizon_core::ActiveTheme::theme(cx).depth.groove;
    div()
        .flex()
        .flex_none()
        .w(px(2.))
        .h(px(height))
        .child(div().w(px(1.)).h_full().rounded_l(px(1.)).bg(dark))
        .child(div().w(px(1.)).h_full().rounded_r(px(1.)).bg(light))
}

/// The index a roving key moves to from `current` over `count` items (web `useRoving`, no wrap): `next`/`prev` step
/// and clamp at the ends, Home/End jump; disabled items are skipped. `None` when `key` is not a move.
pub(crate) fn roving(
    key: &str,
    next: &str,
    prev: &str,
    current: usize,
    count: usize,
    disabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    let enabled: Vec<usize> = (0..count).filter(|&i| !disabled(i)).collect();
    let at = enabled.iter().position(|&i| i == current)?;
    let last = enabled.len().checked_sub(1)?;
    let to = match key {
        "home" => 0,
        "end" => last,
        k if k == next => (at + 1).min(last),
        k if k == prev => at.saturating_sub(1),
        _ => return None,
    };
    Some(enabled[to])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roving_clamps_and_skips_disabled() {
        let off = |i: usize| i == 1;
        assert_eq!(roving("down", "down", "up", 0, 4, off), Some(2));
        assert_eq!(roving("down", "down", "up", 3, 4, off), Some(3));
        assert_eq!(roving("up", "down", "up", 2, 4, off), Some(0));
        assert_eq!(roving("end", "down", "up", 0, 4, |i| i == 3), Some(2));
        assert_eq!(roving("home", "down", "up", 3, 4, |i| i == 0), Some(1));
        assert_eq!(roving("left", "down", "up", 0, 4, off), None);
    }

    #[test]
    fn ease_out_endpoints() {
        assert_eq!(ease_out(0.), 0.);
        assert_eq!(ease_out(1.), 1.);
        assert!(ease_out(0.5) > 0.8);
    }
}
