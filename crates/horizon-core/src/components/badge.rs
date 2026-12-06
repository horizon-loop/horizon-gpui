//! `Badge`: small status label (web `data/Badge.tsx`).
//!
//! Web: `inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-full text-hz-xs font-medium`; small
//! `h-4 px-2`, icons 10px; medium `h-5.5 px-2.5`, icons 12px. Solid = tone fill + fill text (the `ai` fill is the AI
//! gradient), soft = tone tint + tint text, outline = 1px tone border + tone foreground (the `ai` border is the AI
//! gradient ring around a `surface` fill). A non-solid `ai` badge tints its icon with the AI hue (body text stays ink).

use crate::sp;
use crate::components::icon::{Icon, IconName};
use crate::components::text::exact_line_with;
use crate::theme::ActiveTheme;
use crate::tone::Tone;
use gpui::{App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px, relative};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BadgeVariant {
    Solid,
    #[default]
    Soft,
    Outline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BadgeSize {
    Sm,
    #[default]
    Md,
}

#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: Tone,
    variant: BadgeVariant,
    size: BadgeSize,
    icon: Option<IconName>,
}

impl Badge {
    /// Accent, soft, medium (the web defaults).
    pub fn new(label: impl Into<SharedString>) -> Self {
        Badge { label: label.into(), tone: Tone::Accent, variant: BadgeVariant::Soft, size: BadgeSize::Md, icon: None }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: BadgeSize) -> Self {
        self.size = size;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let tone = self.tone.colors(theme);
        let xs = theme.text.xs;
        let (height, pad, icon_px) = match self.size {
            BadgeSize::Sm => (16., 8., 10.),
            BadgeSize::Md => (22., 10., 12.),
        };
        let fg = match self.variant {
            BadgeVariant::Solid => tone.fill_fg,
            BadgeVariant::Soft => tone.tint_fg,
            BadgeVariant::Outline => tone.fg,
        };
        let ai_gradient = (self.tone == Tone::Ai && self.variant != BadgeVariant::Soft)
            .then(|| theme.depth.ai.face.split_halves())
            .flatten();
        let surface = theme.color.surface;
        let icon_color = (self.tone == Tone::Ai && self.variant != BadgeVariant::Solid).then_some(tone.hue);
        let r = px(height / 2.);

        let base = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(4.))
            .h(px(height))
            .px(sp(pad))
            .rounded_full()
            .whitespace_nowrap()
            .text_size(px(xs.size))
            .line_height(px(xs.line_height))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg);
        // The 3-stop AI gradient as two halves (GPUI gradients have two stops).
        let ai_halves = |base: gpui::Div, (split, left, right): (f32, gpui::Background, gpui::Background)| {
            base.child(div().absolute().top_0().bottom_0().left_0().w(relative(split)).rounded_l(r).bg(left))
                .child(div().absolute().top_0().bottom_0().right_0().w(relative(1. - split)).rounded_r(r).bg(right))
        };
        let base = match self.variant {
            // Web `bg-hz-ai`.
            BadgeVariant::Solid => match ai_gradient {
                Some(gradient) => ai_halves(base, gradient),
                None => base.bg(tone.fill),
            },
            BadgeVariant::Soft => base.bg(tone.tint),
            // Web `border-hz-ai`: a 1px gradient ring (the gradient under a `surface` fill inset 1px). The border's
            // 1px of layout becomes padding.
            BadgeVariant::Outline => match ai_gradient {
                Some(gradient) => {
                    let fill = div().absolute().top(px(1.)).bottom(px(1.)).left(px(1.)).right(px(1.));
                    ai_halves(base.px(sp(pad + 1.)), gradient).child(fill.rounded(r - px(1.)).bg(surface))
                }
                None => base.border_1().border_color(tone.border),
            },
        };
        base.children(self.icon.map(|icon| {
            let icon = Icon::new(icon).size(px(icon_px));
            match icon_color {
                Some(color) => icon.color(color),
                None => icon,
            }
        }))
        .child(exact_line_with(self.label, xs.size, None, Some(FontWeight::MEDIUM), window))
    }
}
