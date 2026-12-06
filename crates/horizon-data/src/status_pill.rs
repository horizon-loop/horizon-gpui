//! `StatusPill`: keycap status readout, an icon plus a mono caps `LABEL · DETAIL` (web `data/StatusPill.tsx`).
//!
//! Web: `inline-flex h-[34px] shrink-0 items-center gap-2.5 whitespace-nowrap rounded-full bg-hz-key pl-3 pr-4
//! shadow-hz-key`; glyph 16px (stroke 1.8; the bundled icons draw 1.6) in the status hue; label `hz-caps
//! text-[12.5px] tracking-[0.14em] text-hz-fg-muted`. Two animations:
//! - `syncing`: the glyph turns once per 2.4s (`hz-animate-spin`);
//! - `ai`: `hz-ai-shimmer`, a 300%-wide gradient (`fg-muted, ai-text-1 35%, ai-text-2 50%, ai-text-3 65%, fg-muted`)
//!   clipped to the text and sliding from `200%` to `-200%` over 2.4s.
//!
//! Each runs in an isolated cached view ([`horizon_core::motion::isolated`]) keyed under the pill's id, only while
//! `animate` is on (default) and motion is not reduced. At rest the glyph sits at 0° and the shimmer at CSS's base
//! `background-position: 0%` ([`REST`]: muted ink turning AI blue to the right), where web reduced motion settles,
//! and the animated shimmer starts there too, so turning motion on or off never jumps. GPUI has no gradient text, so the
//! shimmer colours each glyph from the gradient at its centre (one canvas, [`crate::text::caps`]).

use horizon_core::sp;
use crate::text::{Ink, caps, caps_width};
use gpui::{
    Animation, AnimationExt, App, Context, ElementId, Hsla, IntoElement, ParentElement, Render, RenderOnce,
    SharedString, StyleRefinement, Styled, Transformation, Window, div, percentage, px,
};
use horizon_core::color::{Oklch, mix};
use horizon_core::components::{IconName, icon_svg};
use horizon_core::{ActiveTheme, Surface, Theme, motion};
use std::time::Duration;

/// Web `status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PillStatus {
    #[default]
    Ok,
    Syncing,
    Warning,
    Error,
    Ai,
    Idle,
}

impl PillStatus {
    pub const ALL: [PillStatus; 6] = [Self::Ok, Self::Syncing, Self::Warning, Self::Error, Self::Ai, Self::Idle];

    pub fn icon(self) -> IconName {
        match self {
            Self::Ok => IconName::Success,
            Self::Syncing => IconName::Synced,
            Self::Warning => IconName::Warning,
            Self::Error => IconName::Error,
            Self::Ai => IconName::Sparkles,
            Self::Idle => IconName::Circle,
        }
    }

    pub fn hue(self, theme: &Theme) -> Hsla {
        let c = &theme.color;
        match self {
            Self::Ok => c.success,
            Self::Syncing | Self::Warning => c.warning,
            Self::Error => c.danger,
            Self::Ai => c.ai_2,
            Self::Idle => c.fg_subtle,
        }
    }

    /// Whether the status has an animation (syncing spin, ai shimmer).
    pub fn is_live(self) -> bool {
        matches!(self, Self::Syncing | Self::Ai)
    }
}

#[derive(IntoElement)]
pub struct StatusPill {
    status: PillStatus,
    label: SharedString,
    detail: Option<SharedString>,
    animate: bool,
    id: Option<ElementId>,
}

impl StatusPill {
    pub fn new(status: PillStatus, label: impl Into<SharedString>) -> Self {
        StatusPill { status, label: label.into(), detail: None, animate: true, id: None }
    }

    /// Shown after the label as `LABEL · DETAIL`.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Run the syncing spin / ai shimmer. Default true; off renders their resting frame and requests no frames.
    pub fn animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }

    /// Keys the animated view. Default: the label, unique among the pills of one row.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The caps text, before upper-casing.
    pub fn text(&self) -> SharedString {
        match &self.detail {
            Some(detail) => format!("{} · {}", self.label, detail).into(),
            None => self.label.clone(),
        }
    }

    /// Whether this pill animates now.
    pub fn animates(&self, cx: &App) -> bool {
        self.animate && self.status.is_live() && !motion::reduced(cx)
    }
}

const SIZE: f32 = 12.5;
const LINE: f32 = 18.;
const TRACKING: f32 = 0.14;
const PERIOD: Duration = Duration::from_millis(2400);
/// Shimmer progress at CSS's base `background-position: 0%` (`200 - 400 t = 0`).
const REST: f32 = 0.5;

/// The shimmer gradient's colour at `g` (0..1 across the 300%-wide image).
fn shimmer_at(stops: &[(f32, Oklch); 5], g: f32) -> Hsla {
    let i = stops.iter().rposition(|(at, _)| *at <= g).unwrap_or(0).min(stops.len() - 2);
    let ((a_at, a), (b_at, b)) = (stops[i], stops[i + 1]);
    mix(a, b, ((g - a_at) / (b_at - a_at)).clamp(0., 1.)).into()
}

/// The shimmer ink at animation progress `t` (0..1). CSS: image 3W wide, `background-position: X%` puts its left edge
/// at `(W - 3W) * X/100 = W (8t - 4)` for `X = 200 - 400t`, repeating; a point `f` (0..1) across the label samples
/// `((f - 8t + 4) mod 3) / 3`.
fn shimmer_ink(theme: &Theme, t: f32) -> Ink {
    let o = &theme.oklch;
    let stops = [(0., o.fg_muted), (0.35, o.ai_text_1), (0.5, o.ai_text_2), (0.65, o.ai_text_3), (1., o.fg_muted)];
    Ink::Across(Box::new(move |f| shimmer_at(&stops, (f - 8. * t + 4.).rem_euclid(3.) / 3.)))
}

struct SpinView {
    color: Hsla,
}

impl Render for SpinView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        icon_svg(IconName::Synced, px(16.)).text_color(self.color).with_animation(
            "spin",
            Animation::new(PERIOD).repeat(),
            |glyph, t| glyph.with_transformation(Transformation::rotate(percentage(t))),
        )
    }
}

struct ShimmerView {
    text: SharedString,
}

impl Render for ShimmerView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.text.clone();
        // The canvas is rebuilt each frame with the frame's ink; shaping hits GPUI's line layout cache.
        div().size_full().with_animation("shimmer", Animation::new(PERIOD).repeat(), move |this, t| {
            this.child(ShimmerText { text: text.clone(), t: (t + REST).fract() })
        })
    }
}

#[derive(IntoElement)]
struct ShimmerText {
    text: SharedString,
    t: f32,
}

impl RenderOnce for ShimmerText {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = shimmer_ink(theme, self.t);
        caps(&self.text, SIZE, LINE, TRACKING, theme.font.mono.clone(), ink, window)
    }
}

impl RenderOnce for StatusPill {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let animates = self.animates(cx);
        let text = self.text();
        let status = self.status;
        let id = self.id.unwrap_or_else(|| ElementId::Name(self.label.clone()));
        let (hue, fg_muted, mono) = {
            let theme = cx.theme();
            (status.hue(theme), theme.color.fg_muted, theme.font.mono.clone())
        };

        let glyph = match status {
            PillStatus::Syncing if animates => {
                let style = StyleRefinement::default().size(sp(16.)).flex_none();
                let update = |view: &mut SpinView| std::mem::replace(&mut view.color, hue) != hue;
                motion::isolated((id.clone(), "spin"), style, window, cx, |_| SpinView { color: hue }, update)
            }
            _ => icon_svg(status.icon(), px(16.)).text_color(hue).into_any_element(),
        };

        let label = match status {
            PillStatus::Ai if animates => {
                let width = caps_width(&text, SIZE, TRACKING, mono, window);
                let style = StyleRefinement::default().w(width).h(px(LINE)).flex_none();
                let update = |view: &mut ShimmerView| std::mem::replace(&mut view.text, text.clone()) != text;
                motion::isolated((id, "shimmer"), style, window, cx, |_| ShimmerView { text: text.clone() }, update)
            }
            // At rest: CSS's base `background-position: 0%` (what reduced motion settles on).
            PillStatus::Ai => {
                caps(&text, SIZE, LINE, TRACKING, mono, shimmer_ink(cx.theme(), REST), window).into_any_element()
            }
            _ => caps(&text, SIZE, LINE, TRACKING, mono, Ink::Solid(fg_muted), window).into_any_element(),
        };

        let key = cx.theme().depth.key.clone();
        Surface::on(div(), key, 17.)
            .height(34.)
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(10.))
            .pl(sp(12.))
            .pr(sp(16.))
            .child(glyph)
            .child(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shimmer_rest_samples_the_first_third() {
        // Rest (`background-position: 0%`): a point f across the label samples g = f / 3 of the 300% image, from
        // fg-muted (0) towards ai-text-1 (0.35), as the web settles under reduced motion.
        for f in [0., 0.5, 1.] {
            let g: f32 = (f - 8. * REST + 4.).rem_euclid(3.) / 3.;
            assert!((g - f / 3.).abs() < 1e-5, "{f}: {g}");
        }
    }
}
