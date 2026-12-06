//! `Skeleton`: loading placeholder bars (web `feedback/Skeleton.tsx`, `hz-animate-skeleton`).
//!
//! The web bar is `linear-gradient(90deg, hover-2, pressed 50%, hover-2)` at `background-size: 200%`, repeating,
//! swept by `background-position: 200% → -200%` over 1.8 s ease-in-out. That is a triangle wave of period 2W
//! (W = bar width) moving 4W per cycle, so a bar always shows exactly one rise and one fall. GPUI gradients have two
//! stops, so each bar paints its rounded quad twice, once per ramp, each clipped (content mask) to its ramp's span:
//! the corner radius stays exact for every segment, and nothing else is drawn.
//!
//! All bars of one skeleton are painted by one isolated cached view ([`horizon_core::motion::isolated`]); frames run
//! only while it is visible and animated, none under reduced motion or with [`Skeleton::animated`] off.

use horizon_core::sp;
use crate::easing;
use gpui::{
    Animation, AnimationExt, App, Bounds, ContentMask, Context, Corners, ElementId, Hsla, IntoElement, Length,
    ParentElement, Pixels, Refineable, Render, RenderOnce, StyleRefinement, Styled, Window, canvas, div, fill,
    linear_color_stop, linear_gradient, point, px, relative, size,
};
use horizon_core::{ActiveTheme, motion};
use std::time::Duration;

/// Corner radius (web `radius`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SkeletonRadius {
    #[default]
    Chip,
    Control,
    Card,
    Full,
}

/// Web `h-2.5`: the default bar height.
const BAR_H: f32 = 10.;
/// Web `gap-2` between lines.
const LINE_GAP: f32 = 8.;
/// Web `hz-skeleton 1.8s ease-in-out infinite`.
const CYCLE: Duration = Duration::from_millis(1800);

#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    width: Option<Length>,
    height: Option<f32>,
    radius: SkeletonRadius,
    lines: Option<usize>,
    animated: bool,
}

impl Skeleton {
    /// Full width, 3 lines (the last 60% wide), 10px bars. `id` keys the animated view: unique among siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Skeleton { id: id.into(), width: None, height: None, radius: SkeletonRadius::Chip, lines: None, animated: true }
    }

    /// `px(40.)` or `relative(0.66)`; default the full width. Setting a width or height makes the default 1 line.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Bar height in px (default 10).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn radius(mut self, radius: SkeletonRadius) -> Self {
        self.radius = radius;
        self
    }

    /// Rows of placeholder text; the last is 60% wide. Default 3, or 1 when a width or height is given.
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = Some(lines);
        self
    }

    /// The shimmer sweep (default on, like the web). Off paints the resting gradient and never requests frames:
    /// use it for many placeholders at once (a loading table).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    lines: usize,
    bar: f32,
    radius: f32,
    low: Hsla,
    high: Hsla,
}

impl Look {
    fn height(&self) -> f32 {
        self.lines as f32 * self.bar + (self.lines - 1) as f32 * LINE_GAP
    }
}

/// Paints one bar at sweep `phase` (0..1 of the eased cycle; 0 is the web's rest frame).
fn paint_bar(bounds: Bounds<Pixels>, radius: f32, phase: f32, low: Hsla, high: Hsla, window: &mut Window) {
    let w = f32::from(bounds.size.width);
    if w <= 0. {
        return;
    }
    let radius = radius.min(f32::from(bounds.size.height) / 2.);
    // The image's left edge: background-position 200% → -200% of (W - 2W) = -2W → +2W.
    let offset = -2. * w + 4. * w * phase;
    // Ramps start every W from `offset`; the first one at or left of 0.
    let first = offset - ((offset / w).floor()) * w - w;
    for k in 0..3 {
        let start = first + k as f32 * w;
        if start >= w {
            break;
        }
        let rising = (((start - offset) / w).round() as i64).rem_euclid(2) == 0;
        let (from, to) = if rising { (low, high) } else { (high, low) };
        let lo = start.max(0.);
        let hi = (start + w).min(w);
        if hi <= lo {
            continue;
        }
        let mask = Bounds::new(point(bounds.origin.x + px(lo), bounds.origin.y), size(px(hi - lo), bounds.size.height));
        let background =
            linear_gradient(90., linear_color_stop(from, start / w), linear_color_stop(to, (start + w) / w));
        window.with_content_mask(Some(ContentMask { bounds: mask }), |window| {
            window.paint_quad(fill(bounds, background).corner_radii(Corners::all(px(radius))));
        });
    }
}

/// The bars at `phase`.
fn bars(look: Look, phase: f32) -> gpui::Div {
    div().flex().flex_col().gap(sp(LINE_GAP)).size_full().children((0..look.lines).map(move |i| {
        let last = look.lines > 1 && i + 1 == look.lines;
        div().h(px(look.bar)).flex_none().w(if last { relative(0.6) } else { relative(1.) }).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint_bar(bounds, look.radius, phase, look.low, look.high, window),
            )
            .size_full(),
        )
    }))
}

struct SkeletonView {
    look: Look,
}

impl Render for SkeletonView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.look;
        if motion::reduced(cx) {
            return bars(look, 0.).into_any_element();
        }
        div()
            .size_full()
            .with_animation("hz-skeleton", Animation::new(CYCLE).repeat(), move |this, t| {
                this.child(bars(look, easing::ease_in_out(t)))
            })
            .into_any_element()
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let lines = self.lines.unwrap_or(if self.width.is_some() || self.height.is_some() { 1 } else { 3 }).max(1);
        let bar = self.height.unwrap_or(BAR_H);
        let radius = match self.radius {
            SkeletonRadius::Chip => theme.radius.chip,
            SkeletonRadius::Control => theme.radius.control,
            SkeletonRadius::Card => theme.radius.card,
            SkeletonRadius::Full => bar / 2.,
        };
        let look = Look { lines, bar, radius, low: theme.color.hover_2, high: theme.color.pressed };
        let width = self.width.unwrap_or(relative(1.).into());
        let mut style = StyleRefinement::default().h(px(look.height())).flex_none();
        style.size.width = Some(width);
        if !self.animated {
            let mut el = bars(look, 0.);
            el.style().refine(&style);
            return el.into_any_element();
        }
        motion::isolated(
            (self.id, "hz-skeleton"),
            style,
            window,
            cx,
            |_| SkeletonView { look },
            |view: &mut SkeletonView| {
                let changed = view.look != look;
                view.look = look;
                changed
            },
        )
    }
}
