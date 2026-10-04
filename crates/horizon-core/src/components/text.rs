//! `Text`: one themed text run (port of GPUIX `foundations/Text.tsx`).
//!
//! Colour, family and weight are optional and otherwise inherit through GPUI's text-style cascade, which plays the
//! role of GPUIX's `ForegroundContext`: a Card sets `fg` on its box, a Tag `fg-muted`, and every `Text` inside paints
//! in that colour unless told otherwise.

use crate::theme::ActiveTheme;
use crate::tokens::{TextScale, TextStep};
use gpui::{
    App, Div, FontWeight, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*,
    px,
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
                    div().absolute().top_0().left(px(i as f32 * cell)).child(SharedString::from(ch.to_string()))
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
                .child(text),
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
    div().flex_none().w(width).whitespace_nowrap().child(text)
}
