//! `ProgressBar` and `ProgressRing` (web `feedback/Progress.tsx`).
//!
//! Determinate values transition over 260 ms (`tween`). The indeterminate sweep, the indeterminate ring's spin and
//! the `ai` shimmer animate in small isolated cached views ([`horizon_core::motion::isolated`]); each animation's
//! first frame is the web's resting frame (what the web shows with motion reduced).

use horizon_core::sp;
use crate::easing;
use crate::glyph::{self, Glyph};
use crate::tween;
use gpui::{
    Animation, AnimationExt, AnyElement, App, Context, ElementId, FontWeight, Hsla, IntoElement, ParentElement,
    Refineable, Render, RenderOnce, SharedString, StyleRefinement, Styled, Window, canvas, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder, px, relative,
};
use horizon_core::components::text::web_text;
use horizon_core::color::Oklch;
use horizon_core::{ActiveTheme, Theme, Tone, motion};
use std::time::Duration;

/// Progress colour. `Ink` is the quiet default for determinate progress; indeterminate progress defaults to
/// `Accent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProgressTone {
    Ink,
    Accent,
    Success,
    Warning,
    Danger,
    /// The AI gradient (bars) / gradient stroke (rings), with a shimmer sweep on bars.
    Ai,
}

impl ProgressTone {
    pub const ALL: [ProgressTone; 6] = [
        ProgressTone::Ink,
        ProgressTone::Accent,
        ProgressTone::Success,
        ProgressTone::Warning,
        ProgressTone::Danger,
        ProgressTone::Ai,
    ];

    fn tone(self) -> Tone {
        match self {
            ProgressTone::Ink => Tone::Neutral,
            ProgressTone::Accent => Tone::Accent,
            ProgressTone::Success => Tone::Success,
            ProgressTone::Warning => Tone::Warning,
            ProgressTone::Danger => Tone::Danger,
            ProgressTone::Ai => Tone::Ai,
        }
    }

    /// Solid fill / stroke (web `TONE_FILL` / `TONE_STROKE`; `ai` strokes with its mid hue).
    fn solid(self, theme: &Theme) -> Hsla {
        self.tone().colors(theme).fill
    }
}

fn resolve_tone(tone: Option<ProgressTone>, indeterminate: bool) -> ProgressTone {
    tone.unwrap_or(if indeterminate { ProgressTone::Accent } else { ProgressTone::Ink })
}

/// Track height (web `xs` 2, `sm` 4, `md` 6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProgressSize {
    Xs,
    #[default]
    Sm,
    Md,
}

impl ProgressSize {
    fn height(self) -> f32 {
        match self {
            ProgressSize::Xs => 2.,
            ProgressSize::Sm => 4.,
            ProgressSize::Md => 6.,
        }
    }
}

/// Web `hz-animate-indeterminate`: a 40% segment, `translateX(-100% → 250%)`, 1.3 s `--hz-ease-in-out`.
const SWEEP: Duration = Duration::from_millis(1300);
/// Web `hz-animate-shimmer`: 1.6 s linear.
const SHIMMER: Duration = Duration::from_millis(1600);
/// Web `hz-animate-spin`: 0.8 s per turn.
const SPIN: Duration = Duration::from_millis(800);

/// Fraction of the sweep cycle at which the segment sits at `translateX(0)`, the web's resting frame: the
/// animation starts there, so its first frame matches a still web shot.
fn sweep_rest() -> f32 {
    let target = 1. / 3.5;
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.;
        if easing::hz_ease_in_out(mid) < target { lo = mid } else { hi = mid }
    }
    (lo + hi) / 2.
}

/// The bar fill: solid, or the `bg-hz-ai` gradient as two Oklab halves (GPUI gradients have two stops).
fn fill(tone: ProgressTone, radius: f32, theme: &Theme) -> gpui::Div {
    let bar = div().size_full().rounded(px(radius));
    match (tone, theme.depth.ai.face.split_halves()) {
        (ProgressTone::Ai, Some((split, left, right))) => bar
            .flex()
            .child(div().h_full().w(relative(split)).rounded_l(px(radius)).bg(left))
            .child(div().h_full().flex_1().rounded_r(px(radius)).bg(right)),
        _ => bar.bg(tone.solid(theme)),
    }
}

/// `hz-animate-shimmer`: a `transparent → fg 10% → transparent` band twice the box wide, sweeping from past the
/// left edge (its rest position, invisible) to past the right edge.
struct ShimmerView {
    peak: Hsla,
}

impl Render for ShimmerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clip = div().size_full().overflow_hidden();
        if motion::reduced(cx) {
            return clip.into_any_element();
        }
        let (peak, clear) = (self.peak, self.peak.opacity(0.));
        let half = |from: Hsla, to: Hsla| {
            div().flex_1().h_full().bg(linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.)))
        };
        let band = div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(relative(2.))
            .flex()
            .child(half(clear, peak))
            .child(half(peak, clear));
        clip.child(band.with_animation("hz-shimmer", Animation::new(SHIMMER).repeat(), |band, t| {
            band.left(relative(-2. + 3. * t))
        }))
        .into_any_element()
    }
}

fn shimmer(id: ElementId, window: &mut Window, cx: &mut App) -> AnyElement {
    let peak = cx.theme().color.fg.opacity(0.1);
    let style = StyleRefinement::default().absolute().inset_0();
    motion::isolated(
        id,
        style,
        window,
        cx,
        |_| ShimmerView { peak },
        |view: &mut ShimmerView| {
            let changed = view.peak != peak;
            view.peak = peak;
            changed
        },
    )
}

/// The indeterminate segment, covering the track.
struct SweepView {
    tone: ProgressTone,
    radius: f32,
}

impl SweepView {
    /// The resting frame: the segment at `translateX(0)`.
    fn rest(&self, cx: &App) -> gpui::Div {
        div().size_full().child(div().absolute().top_0().bottom_0().left_0().w(relative(0.4)).child(fill(
            self.tone,
            self.radius,
            cx.theme(),
        )))
    }
}

impl Render for SweepView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if motion::reduced(cx) {
            return self.rest(cx).into_any_element();
        }
        let segment =
            div().absolute().top_0().bottom_0().w(relative(0.4)).child(fill(self.tone, self.radius, cx.theme()));
        let root = div().size_full();
        let rest = sweep_rest();
        root.child(segment.with_animation("hz-indeterminate", Animation::new(SWEEP).repeat(), move |segment, t| {
            let progress = easing::hz_ease_in_out((t + rest).fract());
            segment.left(relative(0.4 * (-1. + 3.5 * progress)))
        }))
        .into_any_element()
    }
}

/// Determinate or indeterminate bar with an optional label row (label left, percentage right).
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    value: f32,
    max: f32,
    indeterminate: bool,
    tone: Option<ProgressTone>,
    size: ProgressSize,
    label: Option<SharedString>,
    show_value: bool,
    animated: bool,
    style: StyleRefinement,
}

impl ProgressBar {
    /// Value 0 of 100, `ink`, `sm`, percentage shown. `id` keys its transition and animated views.
    pub fn new(id: impl Into<ElementId>) -> Self {
        ProgressBar {
            id: id.into(),
            value: 0.,
            max: 100.,
            indeterminate: false,
            tone: None,
            size: ProgressSize::Sm,
            label: None,
            show_value: true,
            animated: true,
            style: StyleRefinement::default(),
        }
    }

    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Default `Ink`, or `Accent` when indeterminate.
    pub fn tone(mut self, tone: ProgressTone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn size(mut self, size: ProgressSize) -> Self {
        self.size = size;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The percentage at the end of the label row (default on; never for indeterminate bars).
    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    /// Default on. Off holds the indeterminate sweep and the AI shimmer at their resting frames (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl Styled for ProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = resolve_tone(self.tone, self.indeterminate);
        let max = self.max;
        let v = self.value.clamp(0., max.max(0.));
        let fraction = if max > 0. { v / max } else { 0. };
        let pct = (fraction * 100.).round() as i32;
        let height = self.size.height();
        let radius = height / 2.;
        let id = self.id;

        // Animated parts first: they need `&mut App`.
        let animated = self.animated;
        let sweep = self.indeterminate.then(|| {
            let style = StyleRefinement::default().absolute().inset_0();
            if !animated {
                let mut rest = SweepView { tone, radius }.rest(cx);
                rest.style().refine(&style);
                return rest.into_any_element();
            }
            motion::isolated(
                (id.clone(), "hz-sweep"),
                style,
                window,
                cx,
                |_| SweepView { tone, radius },
                |view: &mut SweepView| {
                    let changed = view.tone != tone || view.radius != radius;
                    view.tone = tone;
                    view.radius = radius;
                    changed
                },
            )
        });
        // At rest the shimmer band sits outside the box: nothing to paint.
        let shimmer =
            (tone == ProgressTone::Ai && animated).then(|| shimmer((id.clone(), "hz-shimmer").into(), window, cx));
        let width =
            if self.indeterminate { fraction } else { tween::value((id.clone(), "hz-width"), fraction, window, cx) };

        let theme = cx.theme();
        let c = &theme.color;
        let sm = theme.text.sm;
        let header = self.label.is_some() || (self.show_value && !self.indeterminate);
        let track =
            div().relative().w_full().h(px(height)).flex_none().overflow_hidden().rounded(px(radius)).bg(c.hover_2);
        let track = match sweep {
            Some(sweep) => track.child(sweep).children(shimmer),
            None => track.child(
                div()
                    .relative()
                    .h_full()
                    .w(relative(width))
                    .overflow_hidden()
                    .rounded(px(radius))
                    .child(fill(tone, radius, theme))
                    .children(shimmer),
            ),
        };

        let mut root = div().flex().flex_col().w_full().gap(sp(6.));
        root.style().refine(&self.style);
        root.when(header, |this| {
            this.child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap(sp(12.))
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .child(div().text_color(c.fg_muted).children(self.label.map(web_text)))
                    .when(self.show_value && !self.indeterminate, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .text_color(c.fg_subtle)
                                .child(web_text(SharedString::from(format!("{pct}%")))),
                        )
                    }),
            )
        })
        .child(track)
    }
}

/// What the ring shows in its centre.
enum Center {
    Percent,
    Empty,
    Element(AnyElement),
}

/// Circular progress: a `hover-2` track and the value arc clockwise from 12 o'clock with round caps. Default 32px,
/// 3px stroke; the centre shows the percentage.
#[derive(IntoElement)]
pub struct ProgressRing {
    id: ElementId,
    value: f32,
    size: f32,
    stroke: f32,
    tone: Option<ProgressTone>,
    indeterminate: bool,
    animated: bool,
    center: Center,
}

impl ProgressRing {
    /// Value 0, 32px, stroke 3, `ink`. `id` keys its transition and spin.
    pub fn new(id: impl Into<ElementId>) -> Self {
        ProgressRing {
            id: id.into(),
            value: 0.,
            size: 32.,
            stroke: 3.,
            tone: None,
            indeterminate: false,
            animated: true,
            center: Center::Percent,
        }
    }

    /// 0..=100.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn stroke(mut self, stroke: f32) -> Self {
        self.stroke = stroke;
        self
    }

    /// Default `Ink`, or `Accent` when indeterminate.
    pub fn tone(mut self, tone: ProgressTone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// A quarter arc spinning (no centre text by default).
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Default on. Off holds an indeterminate ring at its resting angle (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Replaces the percentage in the centre (an icon).
    pub fn child(mut self, center: impl IntoElement) -> Self {
        self.center = Center::Element(center.into_any_element());
        self
    }

    /// No centre content.
    pub fn empty(mut self) -> Self {
        self.center = Center::Empty;
        self
    }
}

/// The AI gradient at `t` (0..1): `ai-1 → ai-2 (55%) → ai-3`, interpolated in sRGB like an SVG gradient.
fn ai_at(theme: &Theme, t: f32) -> Hsla {
    let o = &theme.oklch;
    let lerp = |a: Oklch, b: Oklch, t: f32| {
        let (a, b) = (a.to_rgba(), b.to_rgba());
        gpui::Rgba { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: 1. }.into()
    };
    if t <= 0.55 { lerp(o.ai_1, o.ai_2, t / 0.55) } else { lerp(o.ai_2, o.ai_3, (t - 0.55) / 0.45) }
}

/// Segments per turn of an `ai` arc: a GPUI svg is tinted with one colour, so the gradient stroke is cut into short
/// arcs, each in the gradient's colour at its midpoint.
const AI_SEGMENTS: f32 = 36.;
/// Overlap between neighbouring segments (turns), so no seam shows.
const SEAM: f32 = 0.002;

/// Paints the arc `[0, len]` (turns) of the ring in `bounds`.
fn paint_arc(
    bounds: gpui::Bounds<gpui::Pixels>,
    size: f32,
    stroke: f32,
    len: f32,
    color: ArcColor,
    rotation: f32,
    window: &mut Window,
    cx: &App,
) {
    if len <= 0. {
        return;
    }
    match color {
        ArcColor::Solid(color) => {
            glyph::paint(Glyph::arc(size, stroke, 0., len, true), bounds, color, rotation, window, cx)
        }
        ArcColor::Ai => {
            let theme = cx.theme();
            let n = (len * AI_SEGMENTS).ceil().max(2.) as usize;
            let r = (size - stroke) / 2.;
            let step = len / n as f32;
            for i in 0..n {
                let from = i as f32 * step;
                let to = from + step;
                // Screen position of the segment's middle (12 o'clock = 0, clockwise), relative to the centre.
                let a = ((from + to) / 2. - 0.25) * std::f32::consts::TAU;
                let (sx, sy) = (r * a.cos(), r * a.sin());
                // The web gradient runs bottom-left → top-right across the circle's box (svg rotated -90°).
                let t = ((2. * r + sx - sy) / (4. * r)).clamp(0., 1.);
                let first = i == 0;
                let last = i + 1 == n;
                let start = if first { from } else { from - SEAM };
                let seg = to - start + if last { 0. } else { SEAM };
                // Round caps only at the arc's two ends: the first and last segments carry them; inner ones butt.
                let round = first || last;
                glyph::paint(
                    Glyph::arc(size, stroke, start, seg, round),
                    bounds,
                    ai_at(theme, t),
                    rotation,
                    window,
                    cx,
                );
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ArcColor {
    Solid(Hsla),
    Ai,
}

/// The spinning quarter arc of an indeterminate ring.
struct SpinRingView {
    size: f32,
    stroke: f32,
    color: ArcColor,
}

impl Render for SpinRingView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (size, stroke, color) = (self.size, self.stroke, self.color);
        let ring = move |rotation: f32| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| paint_arc(bounds, size, stroke, 0.25, color, rotation, window, cx),
            )
            .size_full()
        };
        if motion::reduced(cx) {
            return div().size_full().child(ring(0.)).into_any_element();
        }
        div()
            .size_full()
            .with_animation("hz-spin", Animation::new(SPIN).repeat(), move |this, t| {
                this.child(ring(t * std::f32::consts::TAU))
            })
            .into_any_element()
    }
}

impl RenderOnce for ProgressRing {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = resolve_tone(self.tone, self.indeterminate);
        let (size, stroke) = (self.size, self.stroke);
        let v = self.value.clamp(0., 100.);
        let color = if tone == ProgressTone::Ai { ArcColor::Ai } else { ArcColor::Solid(tone.solid(cx.theme())) };
        let id = self.id;
        let animated = self.animated;
        let spin = self.indeterminate.then(|| {
            let style = StyleRefinement::default().absolute().inset_0();
            if !animated {
                return canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| paint_arc(bounds, size, stroke, 0.25, color, 0., window, cx),
                )
                .absolute()
                .inset_0()
                .into_any_element();
            }
            motion::isolated(
                (id.clone(), "hz-spin"),
                style,
                window,
                cx,
                |_| SpinRingView { size, stroke, color },
                |view: &mut SpinRingView| {
                    let changed = view.size != size || view.stroke != stroke || view.color != color;
                    *view = SpinRingView { size, stroke, color };
                    changed
                },
            )
        });
        let len = if self.indeterminate { 0. } else { tween::value((id, "hz-ring"), v / 100., window, cx) };

        let theme = cx.theme();
        let track = theme.color.hover_2;
        let font = (size * 0.3).clamp(9., 13.);
        let center = match self.center {
            Center::Percent if !self.indeterminate => {
                Some(web_text(SharedString::from(format!("{}%", v.round() as i32))).into_any_element())
            }
            Center::Percent | Center::Empty => None,
            Center::Element(element) => Some(element),
        };
        div()
            .relative()
            .flex_none()
            .size(px(size))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        glyph::paint(Glyph::ring(size, stroke), bounds, track, 0., window, cx);
                        paint_arc(bounds, size, stroke, len, color, 0., window, cx);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .children(spin)
            .when_some(center, |this, center| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(font))
                        .line_height(px(font * 1.25))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.color.fg)
                        .child(center),
                )
            })
    }
}
