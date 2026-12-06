//! `Loader`: HorizonUI's busy indicators with a shimmering label (web `feedback/Loader.tsx`).
//!
//! Variants: `wave` (4 bars, `hz-wave` 0.9 s alternate, staggered 120 ms), `dots` (3 dots, `hz-pulse-dot` 1.4 s,
//! staggered 160 ms), `orbit` (two dots circling an 18px ring) and `arc` (a 75% arc on a `hover-2` track), both
//! `hz-spin` 0.8 s. The label sweeps a highlight across its glyphs (`hz-shimmer-text` 2.2 s; `hz-ai-shimmer` 2.4 s
//! for the AI tone): CSS clips a moving gradient to the glyphs; here every glyph takes the gradient's colour at its
//! centre each frame (one text run, a colour per glyph).
//!
//! The whole loader is one isolated cached view of a fixed size (the label is shaped once to size it), painting the
//! graphic from one canvas: one frame redraws only this view. Every animation's first frame is the web's resting
//! frame; under reduced motion it stays there and requests no frames.

use horizon_core::sp;
use crate::easing;
use crate::glyph::{self, Glyph};
use crate::paint::{paint_three_stop, sample};
use gpui::{
    Animation, AnimationExt, App, Bounds, Context, Corners, ElementId, HighlightStyle, Hsla, IntoElement,
    ParentElement, Pixels, Refineable, Render, RenderOnce, SharedString, StyleRefinement, Styled, StyledText, Window,
    canvas, div, fill, point, px, size,
};
use horizon_core::components::text::web_text;
use horizon_core::color::Oklch;
use horizon_core::{ActiveTheme, Theme, motion};
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LoaderVariant {
    #[default]
    Wave,
    Dots,
    Orbit,
    Arc,
}

impl LoaderVariant {
    pub const ALL: [LoaderVariant; 4] =
        [LoaderVariant::Wave, LoaderVariant::Dots, LoaderVariant::Orbit, LoaderVariant::Arc];

    /// The graphic's box (web: wave `h-3.5` bars 3px + gap 3; dots `size-1.5` + gap 4; orbit / arc 18px).
    fn graphic_size(self) -> (f32, f32) {
        match self {
            LoaderVariant::Wave => (4. * 3. + 3. * 3., 14.),
            LoaderVariant::Dots => (3. * 6. + 2. * 4., 6.),
            LoaderVariant::Orbit | LoaderVariant::Arc => (18., 18.),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LoaderTone {
    #[default]
    Accent,
    Ai,
}

/// Web `gap-2.5`.
const GAP: f32 = 10.;
/// The common period of every loader animation (0.9 s × 2, 1.4, 0.8, 2.2, 2.4 s all divide it), so one repeating
/// animation drives them all and its phase is plain elapsed seconds.
const PERIOD: f32 = 1663.2;

#[derive(IntoElement)]
pub struct Loader {
    id: ElementId,
    variant: LoaderVariant,
    label: Option<SharedString>,
    tone: LoaderTone,
    animated: bool,
}

impl Loader {
    /// A `wave` loader in the accent tone. `id` keys its animated view: unique among siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Loader { id: id.into(), variant: LoaderVariant::Wave, label: None, tone: LoaderTone::Accent, animated: true }
    }

    pub fn variant(mut self, variant: LoaderVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tone(mut self, tone: LoaderTone) -> Self {
        self.tone = tone;
        self
    }

    /// Default on. Off renders the resting frame and never requests frames (static screenshots, paused galleries).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

/// The label's shaped layout: width and each glyph's byte range and centre (fraction of the width).
#[derive(PartialEq)]
struct LabelLayout {
    text: SharedString,
    width: f32,
    glyphs: Vec<(Range<usize>, f32)>,
}

#[derive(Clone, Copy, PartialEq)]
struct Colors {
    fill: Hsla,
    /// `bg-hz-ai`: `110deg, ai-1, ai-2 55%, ai-3`.
    ai: Option<(Hsla, Hsla, Hsla)>,
    line_strong: Hsla,
    hover_2: Hsla,
}

/// Everything one frame paints; cloned into the animation closure.
#[derive(Clone, PartialEq)]
struct Frame {
    variant: LoaderVariant,
    tone: LoaderTone,
    colors: Colors,
    label: Option<Rc<LabelLayout>>,
    /// Label gradient stops (`hz-shimmer-text` or `hz-ai-shimmer`).
    stops: Rc<[(f32, Oklch)]>,
    /// Label font size and line height.
    text: (f32, f32),
}

struct LoaderView {
    frame: Frame,
}

fn label_stops(theme: &Theme, tone: LoaderTone) -> Rc<[(f32, Oklch)]> {
    let o = &theme.oklch;
    match tone {
        LoaderTone::Accent => {
            Rc::new([(0., o.fg_subtle), (0.4, o.fg_subtle), (0.5, o.fg), (0.6, o.fg_subtle), (1., o.fg_subtle)])
        }
        LoaderTone::Ai => {
            Rc::new([(0., o.fg_muted), (0.35, o.ai_text_1), (0.5, o.ai_text_2), (0.65, o.ai_text_3), (1., o.fg_muted)])
        }
    }
}

/// `hz-wave` bar `i` at `s` seconds: (scaleY, opacity). Starts each bar at full height (the web's rest frame), then
/// alternates 1 → 0.35 → 1 over 0.9 s legs, eased in-out.
fn wave(i: usize, s: f32) -> (f32, f32) {
    let s = s - i as f32 * 0.12;
    if s < 0. {
        return (1., 1.);
    }
    let leg = (s / 0.9).floor() as i64;
    let f = easing::ease_in_out((s / 0.9).fract());
    let k = if leg % 2 == 0 { 1. - f } else { f };
    (0.35 + 0.65 * k, 0.5 + 0.5 * k)
}

/// `hz-pulse-dot` dot `i` at `s` seconds: (scale, opacity); 1 → (0.8, 0.45) → 1 over 1.4 s.
fn pulse(i: usize, s: f32) -> (f32, f32) {
    let s = s - i as f32 * 0.16;
    if s < 0. {
        return (1., 1.);
    }
    let u = (s / 1.4).fract();
    let k = easing::ease_in_out(if u < 0.5 { u * 2. } else { 2. - u * 2. });
    (1. - 0.2 * k, 1. - 0.55 * k)
}

/// Paints the graphic at `s` seconds into `b` (the graphic box).
fn paint_graphic(variant: LoaderVariant, colors: Colors, s: f32, b: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let (x0, y0) = (f32::from(b.origin.x), f32::from(b.origin.y));
    let mark = |bounds: Bounds<Pixels>, radius: f32, opacity: f32, window: &mut Window| match colors.ai {
        Some((a, b, c)) => {
            let fade = |color: Hsla| color.opacity(color.a * opacity);
            paint_three_stop(bounds, radius, 110., (fade(a), fade(b), fade(c)), 0.55, window);
        }
        None => {
            let color = colors.fill.opacity(colors.fill.a * opacity);
            window.paint_quad(fill(bounds, color).corner_radii(Corners::all(px(radius))));
        }
    };
    let rect = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    match variant {
        LoaderVariant::Wave => {
            for i in 0..4 {
                let (scale, opacity) = wave(i, s);
                let h = 14. * scale;
                mark(rect(x0 + i as f32 * 6., y0 + (14. - h) / 2., 3., h), 1.5, opacity, window);
            }
        }
        LoaderVariant::Dots => {
            for i in 0..3 {
                let (scale, opacity) = pulse(i, s);
                let d = 6. * scale;
                let cx = x0 + i as f32 * 10. + 3.;
                mark(rect(cx - d / 2., y0 + 3. - d / 2., d, d), d / 2., opacity, window);
            }
        }
        LoaderVariant::Orbit => {
            // `ring-1 ring-hz-line-strong`: a 1px ring just outside the 18px circle (radius 9.5 in a 20px box).
            let ring = Bounds::new(point(b.origin.x - px(1.), b.origin.y - px(1.)), size(px(20.), px(20.)));
            glyph::paint(Glyph::ring_r(20., 1., 9.5), ring, colors.line_strong, 0., window, cx);
            let a = (s / 0.8).fract() * std::f32::consts::TAU;
            let (cx, cy) = (x0 + 9., y0 + 9.);
            for (k, opacity) in [(0., 1.), (std::f32::consts::PI, 0.6)] {
                let (dx, dy) = ((a + k).sin() * 9., -(a + k).cos() * 9.);
                mark(rect(cx + dx - 3., cy + dy - 3., 6., 6.), 3., opacity, window);
            }
        }
        LoaderVariant::Arc => {
            let rotation = (s / 0.8).fract() * std::f32::consts::TAU;
            glyph::paint(Glyph::ring_r(18., 2., 7.25), b, colors.hover_2, 0., window, cx);
            glyph::paint(Glyph::arc_r(18., 2., 7.25, 0.25, 0.75, true), b, colors.fill, rotation, window, cx);
        }
    }
}

impl Frame {
    fn render(&self, s: f32) -> gpui::Div {
        let (gw, gh) = self.variant.graphic_size();
        let (variant, colors) = (self.variant, self.colors);
        let graphic =
            canvas(|_, _, _| (), move |bounds, _, window, cx| paint_graphic(variant, colors, s, bounds, window, cx))
                .flex_none()
                .w(px(gw))
                .h(px(gh));
        let root = div().flex().items_center().gap(sp(GAP)).size_full().child(graphic);
        let Some(label) = &self.label else { return root };
        // Accent: `background-size: 250%`, 200% → -200% over 2.2 s. AI: 300%, 200% → -200% over 2.4 s. The cycle
        // starts at its midpoint (position 0, the rest frame).
        let (tile, cycle) = match self.tone {
            LoaderTone::Accent => (2.5, 2.2),
            LoaderTone::Ai => (3., 2.4),
        };
        let tau = (s / cycle + 0.5).fract();
        let position = 2. - 4. * tau;
        // background-position p% puts the image's left edge at p% of (W - tile·W).
        let offset = position * (1. - tile);
        let highlights = label.glyphs.iter().map(|(range, center)| {
            let u = ((center - offset) / tile).rem_euclid(1.);
            (range.clone(), HighlightStyle { color: Some(sample(&self.stops, u)), ..Default::default() })
        });
        let text = StyledText::new(label.text.clone()).with_highlights(highlights.collect::<Vec<_>>());
        root.child(
            div()
                .flex_none()
                .w(px(label.width))
                .whitespace_nowrap()
                .text_size(px(self.text.0))
                .line_height(px(self.text.1))
                .child(web_text(text)),
        )
    }
}

impl Render for LoaderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if motion::reduced(cx) {
            return self.frame.render(0.).into_any_element();
        }
        let frame = self.frame.clone();
        div()
            .size_full()
            .with_animation("hz-loader", Animation::new(Duration::from_secs_f32(PERIOD)).repeat(), move |root, t| {
                root.child(frame.render(t * PERIOD))
            })
            .into_any_element()
    }
}

impl RenderOnce for Loader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let sm = theme.text.sm;
        let c = &theme.color;
        let tone_color = match self.tone {
            LoaderTone::Accent => c.accent,
            LoaderTone::Ai => c.ai_2,
        };
        let colors = Colors {
            fill: tone_color,
            ai: (self.tone == LoaderTone::Ai).then_some((c.ai_1, c.ai_2, c.ai_3)),
            line_strong: c.line_strong,
            hover_2: c.hover_2,
        };
        let stops = label_stops(theme, self.tone);
        let text = (sm.size, sm.line_height);
        let label = self.label.map(|text| {
            let run = window.text_style().to_run(text.len());
            let line = window.text_system().shape_line(text.clone(), px(sm.size), &[run], None);
            let width = f32::from(line.width).max(1.);
            let mut glyphs = Vec::with_capacity(text.len());
            let mut indices = text.char_indices().map(|(i, _)| i).peekable();
            while let Some(start) = indices.next() {
                let end = indices.peek().copied().unwrap_or(text.len());
                let x = (f32::from(line.x_for_index(start)) + f32::from(line.x_for_index(end))) / 2.;
                glyphs.push((start..end, x / width));
            }
            Rc::new(LabelLayout { text, width: f32::from(line.width), glyphs })
        });
        let (gw, gh) = self.variant.graphic_size();
        let width = gw + label.as_ref().map_or(0., |l| GAP + l.width);
        let height = gh.max(if label.is_some() { sm.line_height } else { 0. });
        let style = StyleRefinement::default().w(px(width)).h(px(height)).flex_none();
        let frame = Frame { variant: self.variant, tone: self.tone, colors, label, stops, text };
        if !self.animated {
            let mut rest = frame.render(0.);
            rest.style().refine(&style);
            return rest.into_any_element();
        }
        let init = frame.clone();
        motion::isolated(
            (self.id, "hz-loader"),
            style,
            window,
            cx,
            |_| LoaderView { frame: init },
            |view: &mut LoaderView| {
                let changed = view.frame != frame;
                if changed {
                    view.frame = frame;
                }
                changed
            },
        )
    }
}
