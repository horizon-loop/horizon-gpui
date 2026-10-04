//! `Spinner`: indeterminate 270° arc (web `actions/Spinner.tsx`): a 20% track circle and a quarter arc, stroke 2 on a
//! 16 viewBox, turning once per 0.8 s (`hz-animate-spin`).
//!
//! One svg (both strokes in one alpha mask: the track's `stroke-opacity` survives as mask alpha), rasterized once per
//! size and rotated on the GPU. It animates, so it renders in its own isolated cached view
//! ([`crate::motion::isolated`]); under reduced motion it rests at 0° and requests no frames.

use crate::motion;
use crate::theme::ActiveTheme;
use gpui::{
    Animation, AnimationExt, App, Context, ElementId, Hsla, IntoElement, Render, RenderOnce, StyleRefinement, Styled,
    Transformation, Window, percentage, px, svg,
};
use std::time::Duration;

/// Asset path of the spinner glyph served by [`crate::Assets`].
pub const SPINNER_SVG: &str = "horizon/spinner.svg";

/// Spinner colour (web `tone`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerTone {
    /// The inherited text colour.
    #[default]
    Current,
    Accent,
    Ai,
}

#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: f32,
    tone: SpinnerTone,
    color: Option<Hsla>,
}

impl Spinner {
    /// 14px, inherited colour. `id` keys the spinner's animated view: unique among its siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Spinner { id: id.into(), size: 14., tone: SpinnerTone::Current, color: None }
    }

    /// Edge length in px.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn tone(mut self, tone: SpinnerTone) -> Self {
        self.tone = tone;
        self
    }

    /// An explicit colour, over the tone.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

struct SpinnerView {
    size: f32,
    color: Hsla,
}

impl Render for SpinnerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let glyph = svg().path(SPINNER_SVG).size(px(self.size)).flex_none().text_color(self.color);
        if motion::reduced(cx) {
            glyph.into_any_element()
        } else {
            glyph
                .with_animation("spin", Animation::new(Duration::from_millis(800)).repeat(), |glyph, t| {
                    glyph.with_transformation(Transformation::rotate(percentage(t)))
                })
                .into_any_element()
        }
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = &cx.theme().color;
        let color = self.color.unwrap_or(match self.tone {
            SpinnerTone::Current => window.text_style().color,
            SpinnerTone::Accent => c.accent,
            SpinnerTone::Ai => c.ai_2,
        });
        let size = self.size;
        let style = StyleRefinement::default().size(px(size)).flex_none();
        motion::isolated(self.id, style, window, cx, |_| SpinnerView { size, color }, |view: &mut SpinnerView| {
            let changed = view.size != size || view.color != color;
            view.size = size;
            view.color = color;
            changed
        })
    }
}
