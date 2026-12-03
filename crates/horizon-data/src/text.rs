//! Text helpers shared by the data components: tabular figures (web `hz-tabular`) and exact-width runs.

use gpui::{
    Div, FontFeatures, FontWeight, Hsla, IntoElement, LineLayout, ParentElement, Pixels, SharedString, Styled, Window,
    canvas, div, point, px,
};
use horizon_core::components::text::{web_baseline_shift, web_text};
use std::sync::{Arc, LazyLock};

static TABULAR: LazyLock<FontFeatures> = LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

/// Web `hz-tabular` (`font-variant-numeric: tabular-nums`): the OpenType `tnum` feature.
pub fn tabular() -> FontFeatures {
    TABULAR.clone()
}

/// One line of `text` at `size` px, in the given family/weight (default: inherited), optionally with tabular
/// figures, boxed at its exact shaped (fractional) width.
///
/// GPUI ceils a text element's width to a whole px (gpui `elements/text.rs:772`), CSS keeps the fraction; in
/// shrink-wrapped pills that drifts every pill by up to 1px. Same idea as core's `exact_line_with`, plus font
/// features, which the render-time text style does not carry from the enclosing element either.
pub fn line(
    text: SharedString,
    size: f32,
    family: Option<SharedString>,
    weight: Option<FontWeight>,
    tabular_nums: bool,
    window: &mut Window,
) -> Div {
    let mut style = window.text_style();
    if let Some(family) = &family {
        style.font_family = family.clone();
    }
    if let Some(weight) = weight {
        style.font_weight = weight;
    }
    if tabular_nums {
        style.font_features = tabular();
    }
    let run = style.to_run(text.len());
    let width = window.text_system().shape_line(text.clone(), gpui::px(size), &[run], None).width;
    let mut el = div().flex_none().w(width).whitespace_nowrap();
    if let Some(family) = family {
        el = el.font_family(family);
    }
    if let Some(weight) = weight {
        el = el.font_weight(weight);
    }
    if tabular_nums {
        el = el.font_features(tabular());
    }
    el.child(web_text(text))
}

/// Glyph colour of a [`caps`] line.
pub enum Ink {
    Solid(Hsla),
    /// A colour per glyph from the glyph centre's position across the line (0 = left edge, 1 = right edge): a
    /// horizontal gradient clipped to the text (CSS `background-clip: text`), sampled once per glyph.
    Across(Box<dyn Fn(f32) -> Hsla>),
}

/// Web `hz-caps` (mono, uppercase, weight 500, `letter-spacing: <tracking>em`) as one element.
///
/// GPUI has no letter-spacing. Core's `Text::tracking` places each glyph in its own element; this shapes the line
/// once (GPUI's line layout cache) and paints its glyphs from one canvas, each shifted by `tracking * size` per
/// preceding character, so it is cheap enough for repeated labels. Width = shaped width + one spacing per character
/// (CSS adds the spacing after every character, the last included).
pub fn caps(
    text: &str,
    size: f32,
    line_height: f32,
    tracking: f32,
    mono: SharedString,
    ink: Ink,
    window: &mut Window,
) -> impl IntoElement + use<> {
    let (upper, layout, width) = caps_layout(text, size, tracking, mono, window);
    let spacing = tracking * size;
    let advance = layout.font_size * 0.6;
    let line_height = px(line_height);
    // On Chromium's baseline, as `web_text` puts other text.
    let shift = web_baseline_shift(layout.ascent, layout.descent, line_height);
    canvas(
        move |_, _, _| (),
        move |bounds, (), window, _| {
            let baseline =
                bounds.origin.y + (line_height - layout.ascent - layout.descent) / 2. + layout.ascent + shift;
            // Characters before each glyph (glyphs come in text order): the letter-spacing it is shifted by.
            let (mut byte, mut before) = (0, 0);
            for run in &layout.runs {
                for glyph in &run.glyphs {
                    before += upper[byte..glyph.index.max(byte)].chars().count();
                    byte = byte.max(glyph.index);
                    let dx = glyph.position.x + px(spacing * before as f32);
                    let color = match &ink {
                        Ink::Solid(color) => *color,
                        Ink::Across(at) => at(((dx + advance / 2.) / width).clamp(0., 1.)),
                    };
                    let origin = point(bounds.origin.x + dx, baseline);
                    let _ = window.paint_glyph(origin, run.font_id, glyph.id, layout.font_size, color);
                }
            }
        },
    )
    .flex_none()
    .w(width)
    .h(line_height)
}

/// The width [`caps`] lays `text` out at.
pub fn caps_width(text: &str, size: f32, tracking: f32, mono: SharedString, window: &mut Window) -> Pixels {
    caps_layout(text, size, tracking, mono, window).2
}

fn caps_layout(
    text: &str,
    size: f32,
    tracking: f32,
    mono: SharedString,
    window: &mut Window,
) -> (String, Arc<LineLayout>, Pixels) {
    let upper = text.to_uppercase();
    let mut style = window.text_style();
    style.font_family = mono;
    style.font_weight = FontWeight::MEDIUM;
    let run = style.to_run(upper.len());
    let layout = window.text_system().layout_line(&upper, px(size), &[run], None);
    let width = layout.width + px(tracking * size * upper.chars().count() as f32);
    (upper, layout, width)
}
