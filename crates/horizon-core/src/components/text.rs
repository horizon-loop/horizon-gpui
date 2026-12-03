//! `Text`: one themed text run (port of GPUIX `foundations/Text.tsx`).
//!
//! Colour, family and weight are optional and otherwise inherit through GPUI's text-style cascade, which plays the
//! role of GPUIX's `ForegroundContext`: a Card sets `fg` on its box, a Tag `fg-muted`, and every `Text` inside paints
//! in that colour unless told otherwise.

use crate::theme::ActiveTheme;
use crate::tokens::{TextScale, TextStep};
use gpui::{
    AnyElement, App, Div, Element, ElementId, FontWeight, GlobalElementId, Hsla, InspectorElementId, IntoElement,
    LayoutId, ParentElement, Pixels, RenderOnce, SharedString, Styled, Window, div, point, prelude::*, px,
};

/// The theme type scale (`text-hz-*`): font size and line height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextSize {
    /// 11 / 14
    Xs,
    /// 12 / 16
    Sm,
    /// 13 / 18
    #[default]
    Base,
    /// 14 / 20
    Md,
    /// 16 / 22
    Lg,
    /// 20 / 26
    Xl,
    /// 26 / 32 (`2xl`)
    Xxl,
}

impl TextSize {
    pub fn step(self, scale: &TextScale) -> TextStep {
        match self {
            TextSize::Xs => scale.xs,
            TextSize::Sm => scale.sm,
            TextSize::Base => scale.base,
            TextSize::Md => scale.md,
            TextSize::Lg => scale.lg,
            TextSize::Xl => scale.xl,
            TextSize::Xxl => scale.xxl,
        }
    }
}

/// Mono advance in em (JetBrains Mono and the system monos are 0.6em wide).
const MONO_EM: f32 = 0.6;

#[derive(IntoElement)]
pub struct Text {
    text: SharedString,
    size: TextSize,
    weight: Option<FontWeight>,
    color: Option<Hsla>,
    mono: bool,
    italic: bool,
    caps: bool,
    tracking: Option<f32>,
    truncate: bool,
    line_clamp: Option<usize>,
}

impl Text {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Text {
            text: text.into(),
            size: TextSize::Base,
            weight: None,
            color: None,
            mono: false,
            italic: false,
            caps: false,
            tracking: None,
            truncate: false,
            line_clamp: None,
        }
    }

    pub fn size(mut self, size: TextSize) -> Self {
        self.size = size;
        self
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Default: inherited (the enclosing component's foreground, `fg` at the root).
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// Web `hz-caps`: mono, uppercase, weight 500. Untracked unless [`Text::tracking`] is set.
    pub fn caps(mut self) -> Self {
        self.caps = true;
        self
    }

    /// Caps letter-spacing in em. GPUI has no letter-spacing, so tracked caps place each glyph in a fixed
    /// `(0.6 + em)`-wide cell: one element per glyph. Use it for labels that appear once, never in list rows.
    pub fn tracking(mut self, em: f32) -> Self {
        self.tracking = Some(em);
        self
    }

    /// One line, ellipsis at the end; shrinks inside flex rows.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }

    pub fn line_clamp(mut self, lines: usize) -> Self {
        self.line_clamp = Some(lines);
        self
    }
}

impl RenderOnce for Text {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let step = self.size.step(&theme.text);
        let mono = self.mono || self.caps;
        let weight = self.weight.or(self.caps.then_some(FontWeight::MEDIUM));
        let text = if self.caps { self.text.to_uppercase().into() } else { self.text };

        let base = div()
            .text_size(px(step.size))
            .line_height(px(step.line_height))
            .when(mono, |this| this.font_family(theme.font.mono.clone()))
            .when_some(weight, Div::font_weight)
            .when_some(self.color, Div::text_color)
            .when(self.italic, Div::italic);

        match self.tracking.filter(|_| self.caps) {
            Some(tracking) => {
                let cell = step.size * (MONO_EM + tracking);
                let glyphs = text.chars().enumerate().filter(|(_, ch)| *ch != ' ').map(|(i, ch)| {
                    div().absolute().top_0().left(px(i as f32 * cell)).child(web_text(SharedString::from(ch.to_string())))
                });
                base.relative()
                    .flex_none()
                    .w(px(text.chars().count() as f32 * cell))
                    .h(px(step.line_height))
                    .whitespace_nowrap()
                    .when(self.truncate, |this| this.overflow_hidden().flex_shrink(1.).min_w_0())
                    .children(glyphs)
            }
            None => base
                .when(self.truncate, |this| this.truncate().min_w_0())
                // CSS `line-clamp` ends the last line with "…"; GPUI's needs `text_ellipsis` for that.
                .when_some(self.line_clamp, |this, lines| this.line_clamp(lines).text_ellipsis())
                .child(web_text(text)),
        }
    }
}

/// One line of `text` in the inherited text style at `size` px, laid out at its exact (fractional) advance width.
///
/// GPUI's text element ceils its measured width to a whole px (gpui `elements/text.rs:772`); CSS keeps the fraction.
/// In shrink-wrapped chips (Tag) that makes every chip up to 1px wider than the web and a row of them drifts by
/// a px per chip. This wraps the run in a box of the shaped width; the run paints unclipped inside it. Shaping hits
/// GPUI's line layout cache after the first frame.
pub fn exact_line(text: SharedString, size: f32, window: &mut Window) -> Div {
    let run = window.text_style().to_run(text.len());
    exact_box(text, size, run, window)
}

/// [`exact_line`] in another family and/or weight: shapes and paints the run in them (the inherited colour stays).
/// Use it when the enclosing element sets the family or weight, which the render-time text style does not carry yet.
pub fn exact_line_with(
    text: SharedString,
    size: f32,
    family: Option<SharedString>,
    weight: Option<FontWeight>,
    window: &mut Window,
) -> Div {
    let mut style = window.text_style();
    if let Some(family) = &family {
        style.font_family = family.clone();
    }
    if let Some(weight) = weight {
        style.font_weight = weight;
    }
    let run = style.to_run(text.len());
    exact_box(text, size, run, window).when_some(family, Div::font_family).when_some(weight, Div::font_weight)
}

fn exact_box(text: SharedString, size: f32, run: gpui::TextRun, window: &mut Window) -> Div {
    let width = window.text_system().shape_line(text.clone(), px(size), &[run], None).width;
    div().flex_none().w(width).whitespace_nowrap().child(web_text(text))
}

/// How far below GPUI's baseline Chromium draws a line's (often negative): Blink rounds the font's ascent and descent
/// to whole pixels and floors the half-leading, so its baseline sits on a whole CSS pixel; GPUI centres the exact
/// metrics in the line box. Glyphs painted this much lower land on the web's device rows (Inter 12/16: 12 below the
/// line top on the web, 12.37 in GPUI, a device row lower at 2x; 13/18: 14 on the web, 13.73 in GPUI, a row higher).
/// A line shorter than its rounded ascent and descent (`leading-none`) keeps GPUI's centring: there the web lands
/// where GPUI does (Avatar's Inter 11/11 initials, measured at 2x), not on the floored baseline.
pub fn web_baseline_shift(ascent: Pixels, descent: Pixels, line_height: Pixels) -> Pixels {
    zoomed_baseline_shift(ascent, descent, line_height, line_height, 1.)
}

/// [`web_baseline_shift`] for text drawn at `zoom` times its CSS size (Blueprint's canvas): the web lays the line out
/// at its own size and scales the result, so Blink's rounding applies before the zoom. `ascent`, `descent` and
/// `css_line_height` are the drawn (zoomed) values; `line_height` is GPUI's (pixel-snapped) one.
fn zoomed_baseline_shift(
    ascent: Pixels,
    descent: Pixels,
    css_line_height: Pixels,
    line_height: Pixels,
    zoom: f32,
) -> Pixels {
    let (ascent, descent, line_height) = (f32::from(ascent), f32::from(descent), f32::from(line_height));
    let (a, d, l) = (ascent / zoom, descent / zoom, f32::from(css_line_height) / zoom);
    let leading = l - a.round() - d.round();
    if leading < 0. {
        return px(0.);
    }
    let gpui = (line_height - ascent - descent) / 2. + ascent;
    let web = ((leading / 2.).floor() + a.round()) * zoom;
    px(web - gpui)
}

/// A text element (a string, `StyledText`, `InteractiveText`) whose glyphs sit on Chromium's baseline: it lays out as
/// `text` does and paints it [`web_baseline_shift`] lower (the shift is snapped to device pixels), for the inherited
/// text style's font, size and line height. Only the glyphs move, never the layout. Wrap the text leaf itself, inside
/// the box that sets its text style; runs in another font (inline code) keep the prose font's shift.
pub fn web_text(text: impl IntoElement) -> WebText {
    WebText { text: text.into_any_element(), zoom: 1. }
}

/// [`web_text`] for text drawn at `zoom` times its CSS size (its text style already zoomed), as the web scales a
/// laid-out canvas.
pub fn zoomed_web_text(text: impl IntoElement, zoom: f32) -> WebText {
    WebText { text: text.into_any_element(), zoom }
}

/// See [`web_text`].
pub struct WebText {
    text: AnyElement,
    zoom: f32,
}

impl IntoElement for WebText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for WebText {
    /// The baseline shift.
    type RequestLayoutState = Pixels;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Pixels) {
        let style = window.text_style();
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let css_line_height = style.line_height.to_pixels(font_size.into(), rem);
        // As GPUI's text element: the line height snapped to device pixels.
        let line_height = window.pixel_snap(css_line_height);
        let ts = window.text_system();
        let font = ts.resolve_font(&style.font());
        // GPUI lays a line out with the font's ascent and (positive) descent.
        let (ascent, descent) = (ts.ascent(font, font_size), -ts.descent(font, font_size));
        let shift = zoomed_baseline_shift(ascent, descent, css_line_height, line_height, self.zoom);
        (self.text.request_layout(window, cx), shift)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<Pixels>,
        shift: &mut Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_element_offset(point(px(0.), *shift), |window| self.text.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: gpui::Bounds<Pixels>,
        _shift: &mut Pixels,
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.text.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baselines_follow_chromium_rounding() {
        // JetBrains Mono (ascent 1.02, descent 0.3 em) at 12/20: the web's baseline is 14 below the line top.
        let shift = web_baseline_shift(px(12.24), px(3.6), px(20.));
        assert!((f32::from(shift) + 0.32).abs() < 1e-4, "{shift:?}");
        // Inter (0.96875, 0.2412 em) at 13/18: the web's is 14, GPUI's 13.729.
        let shift = web_baseline_shift(px(12.59375), px(3.1357), px(18.));
        assert!((f32::from(shift) - 0.271).abs() < 1e-3, "{shift:?}");
        // Inter at 12/16: the web's is 12, GPUI's 12.365.
        let shift = web_baseline_shift(px(11.625), px(2.8944), px(16.));
        assert!((f32::from(shift) + 0.365).abs() < 1e-3, "{shift:?}");
        // Inter at 11/11 (`leading-none`): GPUI's centring stands.
        assert_eq!(web_baseline_shift(px(10.656), px(2.653), px(11.)), px(0.));
    }
}
