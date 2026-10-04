//! The look the choice controls share (web `inputs/choice.ts`, `styles/tokens.css`): the off well with its
//! `line-strong` hairline, the live hover twins, the keycap thumb, and the small tween the animated parts run on.
//!
//! Everything is painted with native GPUI box shadows, as the CSS `box-shadow` lists are: an outer ring is a 1px
//! spread shadow (takes no layout), `shadow-hz-well` is two inset shadows (dark adds a lit line below). GPUI paints a
//! shadow list bottom to top, CSS top to bottom, so the vectors here are the CSS lists reversed.

use gpui::{Background, BoxShadow, Hsla, Rgba, linear_color_stop, linear_gradient, point, px};
use horizon_core::color::{BLACK, WHITE, alpha, mix, over, parse};
use horizon_core::depth::{Depth, Paint};
use horizon_core::{Theme, ThemeName};
use std::time::{Duration, Instant};

/// Web `DISABLED` (`opacity-45`).
pub(crate) const DISABLED: f32 = 0.45;
/// Web `active:scale-90` on choice controls.
pub(crate) const PRESSED: f32 = 0.9;

fn shadow(color: Hsla, y: f32, blur: f32, spread: f32, inset: bool) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.), px(y)), blur_radius: px(blur), spread_radius: px(spread), inset }
}

/// `--hz-shadow-well` (tokens.css 136 light, 255 dark), bottom to top: inset top shade over an inset 1px ring; dark
/// adds `0 1px 0 white/5%` outside.
pub(crate) fn well_shadows(theme: &Theme) -> Vec<BoxShadow> {
    let (shade, blur, shade_a, ring_a) = match theme.name {
        ThemeName::Light => (parse("oklch(23% 0.01 264)").expect("static token"), 3., 0.12, 0.05),
        ThemeName::Dark => (BLACK, 4., 0.6, 0.45),
    };
    let mut shadows = Vec::with_capacity(4);
    if theme.name == ThemeName::Dark {
        shadows.push(shadow(alpha(WHITE, 0.05).to_hsla(), 1., 0., 0., false));
    }
    shadows.push(shadow(alpha(shade, ring_a).to_hsla(), 0., 0., 1., true));
    shadows.push(shadow(alpha(shade, shade_a).to_hsla(), 1., blur, 0., true));
    shadows
}

/// Web `CHOICE_OFF` (`hz-well ring-1 ring-hz-line-strong`): the well's shadows under a 1px `line-strong` ring.
pub(crate) fn off_shadows(theme: &Theme) -> Vec<BoxShadow> {
    let mut shadows = well_shadows(theme);
    shadows.push(shadow(theme.color.line_strong, 0., 0., 1., false));
    shadows
}

/// Web `CHOICE_LIVE_OFF` hover fill: `color-mix(in oklch, well 88%, fg)`.
pub(crate) fn off_hover(theme: &Theme) -> Hsla {
    mix(theme.oklch.well, theme.oklch.fg, 0.12).to_hsla()
}

/// Applies `f` to the sRGB channels of `color`.
fn map_rgb(color: Hsla, f: impl Fn(f32) -> f32) -> Hsla {
    let c = color.to_rgb();
    Rgba { r: f(c.r).clamp(0., 1.), g: f(c.g).clamp(0., 1.), b: f(c.b).clamp(0., 1.), a: c.a }.into()
}

/// CSS `brightness(k)` on one colour (sRGB multiply).
pub(crate) fn brightness(color: Hsla, k: f32) -> Hsla {
    map_rgb(color, |channel| channel * k)
}

/// `depth` under CSS `brightness(k)`: face and edges multiplied, ring and drops kept (they sit outside the face).
pub(crate) fn brightened(depth: &Depth, k: f32) -> Depth {
    let f = |color| brightness(color, k);
    let face = match depth.face {
        Paint::Solid(color) => Paint::Solid(f(color)),
        Paint::Vertical { top, bottom, end } => Paint::Vertical { top: f(top), bottom: f(bottom), end },
        Paint::Split { split, left, right } => {
            Paint::Split { split, left: (f(left.0), f(left.1)), right: (f(right.0), f(right.1)) }
        }
    };
    Depth { face, edge_top: f(depth.edge_top), edge_bottom: f(depth.edge_bottom), ..depth.clone() }
}

/// The face and shadows of a solid or vertical `depth` (the ink fill), for element styles; disabled (`faded` = the
/// canvas) as [`faded_over`] and [`faded_shadows`] paint it.
pub(crate) fn painted(depth: &Depth, faded: Option<Hsla>) -> (Background, Vec<BoxShadow>) {
    let Some(canvas) = faded else {
        return (depth.face.background().expect("choice fills are solid or vertical"), depth.box_shadows());
    };
    let f = |color| faded_over(color, canvas);
    let face = match depth.face {
        Paint::Solid(color) => Paint::Solid(f(color)),
        Paint::Vertical { top, bottom, end } => Paint::Vertical { top: f(top), bottom: f(bottom), end },
        Paint::Split { .. } => unreachable!("choice fills are solid or vertical"),
    };
    (face.background().expect("solid or vertical"), faded_shadows(depth.box_shadows()))
}

/// The disabled fade (web `opacity-45` on the whole control, one layer). GPUI has no group opacity: `.opacity()`
/// multiplies into every primitive of the subtree, so a thumb or dot inside a faded track would show the track
/// through it, and drops would show through a translucent face. Disabled controls therefore paint opaque faces
/// pre-composited over the canvas ([`faded_over`]) and every shadow at 45% of its alpha: exact for rings and drops
/// outside the face, within `0.45·a·0.55·|canvas − face|` for inset shadows (a few 1/255 steps).
pub(crate) fn faded_shadows(shadows: Vec<BoxShadow>) -> Vec<BoxShadow> {
    shadows.into_iter().map(|s| BoxShadow { color: s.color.opacity(DISABLED), ..s }).collect()
}

/// A colour faded to `DISABLED` and pre-composited over `canvas` (the theme canvas, the usual backdrop), see
/// [`faded_shadows`]. On another backdrop it is off by 55% of the backdrop's difference from the canvas.
pub(crate) fn faded_over(color: Hsla, canvas: Hsla) -> Hsla {
    over(Rgba { a: DISABLED, ..color.to_rgb() }, canvas.to_rgb()).into()
}

/// `--hz-gradient-thumb` (top to bottom `oklch(100% 0 0)` → `oklch(95% 0.002 264)`, both themes); disabled
/// (`faded` = the canvas) pre-composited at 45%.
pub(crate) fn thumb_face(faded: Option<Hsla>) -> Background {
    let fade = |color: Hsla| faded.map_or(color, |canvas| faded_over(color, canvas));
    let bottom = parse("oklch(95% 0.002 264)").expect("static token").to_hsla();
    linear_gradient(180., linear_color_stop(fade(WHITE.to_hsla()), 0.), linear_color_stop(fade(bottom), 1.))
}

/// `--hz-shadow-thumb`: `0 0 0 0.5px black/15%, 0 1px 3px black/25%`, bottom to top; disabled at 45% (see
/// [`faded_shadows`]).
pub(crate) fn thumb_shadows(disabled: bool) -> Vec<BoxShadow> {
    let ring = shadow(alpha(BLACK, 0.15).to_hsla(), 0., 0., 0.5, false);
    let shadows = vec![shadow(alpha(BLACK, 0.25).to_hsla(), 1., 3., 0., false), ring];
    if disabled { faded_shadows(shadows) } else { shadows }
}

/// An absolute layer `outset` px outside the box with a `width` border, corners following the box's `radius`: rings
/// that must stay round (a GPUI spread shadow keeps the box's own corner radius).
pub(crate) fn outline(radius: f32, outset: f32, width: f32, color: Hsla) -> gpui::Div {
    use gpui::{Styled, div};
    let o = px(-outset);
    div().absolute().top(o).bottom(o).left(o).right(o).rounded(px(radius + outset)).border(px(width)).border_color(color)
}

/// `--hz-ease-spring`: `cubic-bezier(0.34, 1.56, 0.64, 1)` (overshoots, then settles).
pub(crate) fn spring(t: f32) -> f32 {
    cubic_bezier(0.34, 1.56, 0.64, 1., t)
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at time `t`: solve x(s) = t by Newton then bisection, return y(s).
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1. - s;
        3. * u * u * s * a + 3. * u * s * s * b + s * s * s
    };
    let slope = |a: f32, b: f32, s: f32| {
        let u = 1. - s;
        3. * u * u * a + 6. * u * s * (b - a) + 3. * s * s * (1. - b)
    };
    let mut s = t;
    for _ in 0..8 {
        let dx = slope(x1, x2, s);
        if dx.abs() < 1e-6 {
            break;
        }
        s = (s - (curve(x1, x2, s) - t) / dx).clamp(0., 1.);
    }
    if (curve(x1, x2, s) - t).abs() > 1e-4 {
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..30 {
            s = (lo + hi) / 2.;
            if curve(x1, x2, s) < t { lo = s } else { hi = s }
        }
    }
    curve(y1, y2, s)
}

/// A value easing from `from` to `to` over a fixed duration; at rest without a start time. Animated parts keep one
/// in their isolated view and request frames only while [`Tween::sample`] says it is still running.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tween {
    from: f32,
    to: f32,
    start: Option<Instant>,
    duration: Duration,
}

impl Tween {
    /// At rest at `value`.
    pub(crate) fn at(value: f32, duration: Duration) -> Self {
        Tween { from: value, to: value, start: None, duration }
    }

    pub(crate) fn target(&self) -> f32 {
        self.to
    }

    /// Retargets to `to`, starting from where the value is now; without motion it jumps.
    pub(crate) fn set(&mut self, to: f32, animate: bool) {
        if to == self.to {
            return;
        }
        let (now, _) = self.sample();
        self.from = now;
        self.to = to;
        self.start = animate.then(Instant::now);
    }

    /// The current value (spring eased) and whether it is still moving.
    pub(crate) fn sample(&self) -> (f32, bool) {
        let Some(start) = self.start else { return (self.to, false) };
        let t = start.elapsed().as_secs_f32() / self.duration.as_secs_f32();
        if t >= 1. {
            (self.to, false)
        } else {
            (self.from + (self.to - self.from) * spring(t), true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_ends_on_its_targets_and_overshoots() {
        assert!(spring(0.).abs() < 1e-4);
        assert!((spring(1.) - 1.).abs() < 1e-4);
        assert!([0.5f32, 0.6, 0.7, 0.8].iter().any(|&t| spring(t) > 1.), "the spring overshoots");
    }
}
