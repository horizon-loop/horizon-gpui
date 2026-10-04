//! Looks shared by the AI components (chat and agents): the AI gradient ring (web `hz-ai-ring`), the live AI label
//! (web `hz-ai-shimmer`), hairlines (`hz-hairline-*`), tabular figures (`hz-tabular`), the AI glow, `shadow-hz-btn`.

use gpui::{
    Animation, AnimationExt, AnyElement, App, Background, BoxShadow, Context, Div, ElementId, FontFeatures, FontWeight,
    HighlightStyle, Hsla, IntoElement, ParentElement, Render, RenderOnce, SharedString, StyleRefinement, Styled,
    StyledText, Window, div, point, prelude::*, px, relative,
};
use horizon_core::color::{Oklch, mix};
use horizon_core::{ActiveTheme, Theme, motion};
use std::ops::Range;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

static TABULAR: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

/// Web `hz-tabular` (`font-variant-numeric: tabular-nums`).
pub fn tabular() -> FontFeatures {
    TABULAR.clone()
}

/// A 1px inset line along one edge (web `hz-hairline-{t,b,l,r}`: `inset 0 1px 0 line`). Takes no layout; paints
/// above the element's background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

pub fn hairline(edge: Edge, color: Hsla) -> BoxShadow {
    let offset = match edge {
        Edge::Top => point(px(0.), px(1.)),
        Edge::Bottom => point(px(0.), px(-1.)),
        Edge::Left => point(px(1.), px(0.)),
        Edge::Right => point(px(-1.), px(0.)),
    };
    BoxShadow { color, offset, blur_radius: px(0.), spread_radius: px(0.), inset: true }
}

/// CSS `ring-N` in `color`: a spread shadow outside the box (takes no layout).
pub fn ring(width: f32, color: Hsla) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(width), inset: false }
}

/// Web `shadow-hz-ai-glow`: `0 0 0 1px ai-2 35%, 0 0 22px ai-2 20%`.
pub fn ai_glow(theme: &Theme) -> Vec<BoxShadow> {
    let ai = theme.color.ai_2;
    vec![
        BoxShadow { color: ai.opacity(0.2), offset: point(px(0.), px(0.)), blur_radius: px(22.), spread_radius: px(0.), inset: false },
        ring(1., ai.opacity(0.35)),
    ]
}

/// The box shadows of `shadow-hz-N` (no ring) for an element that draws its own outline (the AI ring).
pub fn elevation_drops(theme: &Theme, level: usize) -> Vec<BoxShadow> {
    let d = &theme.depth.elevation[level];
    [d.shadow.clone(), d.tight.clone()].into_iter().flatten().collect()
}

/// `shadow-hz-N ring-1 ring-<color>`: the elevation drops plus a 1px outside ring (and the dark lit top edge).
pub fn elevation_with_ring(theme: &Theme, level: usize, ring_color: Hsla) -> Vec<BoxShadow> {
    let mut depth = theme.depth.elevation[level].clone();
    depth.ring = ring_color;
    depth.box_shadows()
}

/// Web `hz-ai-ring` on a box of `radius` filled with `fill`: the 110° AI gradient (`ai-1 → ai-2 55% → ai-3`) at 80%
/// over the box's own fill, masked to the outer 1px. GPUI has no masks or gradient borders: the gradient paints the
/// whole box (two halves split at 0.55, GPUI gradients have two stops) and an opaque face inset 1px covers all but
/// the band. Prepend the returned layers as the box's first children (the box must be `relative` and paint `fill`
/// itself, so the band composites over it as in CSS).
pub fn ai_ring_layers(radius: f32, fill: impl Into<Background>, theme: &Theme) -> [AnyElement; 2] {
    let fill = fill.into();
    let gradient = match theme.depth.ai.face.split_halves() {
        Some((split, left, right)) => div()
            .absolute()
            .inset_0()
            .flex()
            .opacity(0.8)
            .child(div().h_full().w(relative(split)).rounded_l(px(radius)).bg(left))
            .child(div().h_full().flex_1().rounded_r(px(radius)).bg(right)),
        None => div().absolute().inset_0().rounded(px(radius)).bg(theme.color.ai_2).opacity(0.8),
    };
    let face = div().absolute().inset(px(1.)).rounded(px((radius - 1.).max(0.))).bg(fill);
    [gradient.into_any_element(), face.into_any_element()]
}

/// The `hz-ai-shimmer` gradient stops (`fg-muted, ai-text-1 35%, ai-text-2 50%, ai-text-3 65%, fg-muted`).
fn shimmer_stops(theme: &Theme) -> [(f32, Oklch); 5] {
    let o = &theme.oklch;
    [(0., o.fg_muted), (0.35, o.ai_text_1), (0.5, o.ai_text_2), (0.65, o.ai_text_3), (1., o.fg_muted)]
}

fn shimmer_at(stops: &[(f32, Oklch); 5], g: f32) -> Hsla {
    let i = stops.iter().rposition(|(at, _)| *at <= g).unwrap_or(0).min(stops.len() - 2);
    let ((a_at, a), (b_at, b)) = (stops[i], stops[i + 1]);
    mix(a, b, ((g - a_at) / (b_at - a_at)).clamp(0., 1.)).into()
}

/// Shimmer progress at CSS's base `background-position: 0%` (what reduced motion settles on): `200 - 400 t = 0`.
const SHIMMER_REST: f32 = 0.5;
/// Web `hz-ai-shimmer` on labels: 2.4 s linear.
const SHIMMER_PERIOD: Duration = Duration::from_millis(2400);

/// The text's glyph colours at shimmer progress `t`: the 300%-wide gradient's colour under each glyph centre
/// (CSS `background-clip: text`; image left edge at `W (8t - 4)`, so a point `f` across the label samples
/// `((f - 8t + 4) mod 3) / 3`). One highlight per character.
fn shimmer_highlights(
    text: &SharedString,
    size: f32,
    weight: Option<FontWeight>,
    t: f32,
    window: &mut Window,
    cx: &App,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut style = window.text_style();
    if let Some(weight) = weight {
        style.font_weight = weight;
    }
    let run = style.to_run(text.len());
    let line = window.text_system().shape_line(text.clone(), px(size), &[run], None);
    let width = f32::from(line.width).max(1.);
    let stops = shimmer_stops(cx.theme());
    let mut out = Vec::with_capacity(text.len());
    let mut iter = text.char_indices().peekable();
    while let Some((start, ch)) = iter.next() {
        let end = start + ch.len_utf8();
        let x0 = f32::from(line.x_for_index(start));
        let x1 = f32::from(line.x_for_index(end));
        let f = ((x0 + x1) / 2. / width).clamp(0., 1.);
        let color = shimmer_at(&stops, (f - 8. * t + 4.).rem_euclid(3.) / 3.);
        out.push((start..end, HighlightStyle { color: Some(color), ..Default::default() }));
    }
    out
}

/// A label that marks live AI work (web `hz-ai-shimmer`): the AI gradient clipped to the glyphs, sweeping every
/// 2.4 s. At rest (reduced motion, `animated(false)`) it shows CSS's resting frame: `fg-muted` fading towards
/// `ai-text-1` across the label. Animated, it lives in a small isolated cached view whose first frame is the rest.
#[derive(IntoElement)]
pub struct AiLabel {
    id: ElementId,
    text: SharedString,
    size: f32,
    line_height: f32,
    weight: Option<FontWeight>,
    truncate: bool,
    animated: bool,
}

impl AiLabel {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>, size: f32, line_height: f32) -> Self {
        AiLabel {
            id: id.into(),
            text: text.into(),
            size,
            line_height,
            weight: None,
            truncate: false,
            animated: true,
        }
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    pub fn truncate(mut self, truncate: bool) -> Self {
        self.truncate = truncate;
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

fn label_text(text: SharedString, highlights: Vec<(Range<usize>, HighlightStyle)>, truncate: bool) -> Div {
    div()
        .when(truncate, |this| this.min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap())
        .child(StyledText::new(text).with_highlights(highlights))
}

impl RenderOnce for AiLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let AiLabel { id, text, size, line_height, weight, truncate, animated } = self;
        let base = |this: Div| {
            this.text_size(px(size)).line_height(px(line_height)).when_some(weight, |this, w| this.font_weight(w))
        };
        if !animated || motion::reduced(cx) {
            let highlights = shimmer_highlights(&text, size, weight, SHIMMER_REST, window, cx);
            return base(label_text(text, highlights, truncate)).into_any_element();
        }
        // The animated view needs a definite size: the shaped width (shrinkable when truncating) by the line height.
        let mut style = window.text_style();
        if let Some(weight) = weight {
            style.font_weight = weight;
        }
        let run = style.to_run(text.len());
        let width = window.text_system().shape_line(text.clone(), px(size), &[run], None).width.ceil();
        let mut cached = StyleRefinement::default().w(width).h(px(line_height));
        cached = if truncate { cached.flex_shrink(1.).min_w_0() } else { cached.flex_none() };
        let label = text.clone();
        let el = motion::isolated(
            id,
            cached,
            window,
            cx,
            |_| ShimmerView { text: label, size, line_height, weight, truncate },
            |view: &mut ShimmerView| {
                let changed = view.text != text || view.size != size || view.weight != weight;
                view.text = text.clone();
                view.size = size;
                view.line_height = line_height;
                view.weight = weight;
                changed
            },
        );
        el
    }
}

struct ShimmerView {
    text: SharedString,
    size: f32,
    line_height: f32,
    weight: Option<FontWeight>,
    truncate: bool,
}

impl Render for ShimmerView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (text, size, line_height, weight, truncate) =
            (self.text.clone(), self.size, self.line_height, self.weight, self.truncate);
        div()
            .size_full()
            .text_size(px(size))
            .line_height(px(line_height))
            .when_some(weight, |this, w| this.font_weight(w))
            .with_animation("ai-shimmer", Animation::new(SHIMMER_PERIOD).repeat(), move |this, t| {
                this.child(ShimmerFrame { text: text.clone(), size, weight, truncate, t: (t + SHIMMER_REST).fract() })
            })
    }
}

#[derive(IntoElement)]
struct ShimmerFrame {
    text: SharedString,
    size: f32,
    weight: Option<FontWeight>,
    truncate: bool,
    t: f32,
}

impl RenderOnce for ShimmerFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let highlights = shimmer_highlights(&self.text, self.size, self.weight, self.t, window, cx);
        label_text(self.text, highlights, self.truncate)
    }
}

/// Core's `Spinner` in the AI hue, or its resting glyph (no frames) when `animated` is off.
pub fn ai_spinner(id: impl Into<ElementId>, size: f32, animated: bool, theme: &Theme) -> AnyElement {
    use horizon_core::components::{Spinner, spinner::SPINNER_SVG};
    if animated {
        Spinner::new(id).size(size).color(theme.color.ai_2).into_any_element()
    } else {
        gpui::svg().path(SPINNER_SVG).size(px(size)).flex_none().text_color(theme.color.ai_2).into_any_element()
    }
}

/// Web `--hz-shadow-btn` (chips, attachment pills): light `0 0 0 1px ink/8%, 0 1px 2px ink/5%`; dark
/// `0 0 0 1px white/8%, inset 0 1px 0 white/4%` (ink = `oklch(23% 0.01 264)`). Same values as `horizon-data`'s.
pub fn btn_shadow(theme: &Theme) -> Vec<BoxShadow> {
    let shadow = |color: Hsla, y: f32, blur: f32, spread: f32, inset: bool| BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    };
    let ink = |a: f32| -> Hsla { Oklch { l: 0.23, c: 0.01, h: 264., a }.into() };
    let white = |a: f32| -> Hsla { Oklch { l: 1., c: 0., h: 0., a }.into() };
    match theme.name {
        horizon_core::ThemeName::Dark => {
            vec![shadow(white(0.08), 0., 0., 1., false), shadow(white(0.04), 1., 0., 0., true)]
        }
        _ => vec![shadow(ink(0.05), 1., 2., 0., false), shadow(ink(0.08), 0., 0., 1., false)],
    }
}

/// Web `formatDuration` (lib/formatDuration.ts): `340ms` under a second, `4.2s` from one second up.
pub fn format_duration(ms: u64) -> String {
    if ms < 1000 { format!("{ms}ms") } else { format!("{:.1}s", ms as f64 / 1000.) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(format_duration(120), "120ms");
        assert_eq!(format_duration(4200), "4.2s");
        assert_eq!(format_duration(5000), "5.0s");
    }
}
