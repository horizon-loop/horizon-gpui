//! `DeltaPill`: a metric value with its change, a mono value plus an arrow and percentage (web
//! `data/DeltaPill.tsx`).
//!
//! Web: `inline-flex h-5 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full bg-hz-hover px-2 text-hz-xs`;
//! value `font-hz-mono hz-tabular text-hz-fg`; change `inline-flex items-center gap-0.5 font-medium hz-tabular` in the
//! tone's foreground (default: success up, danger down, neutral at zero), a 12px arrow (the AI hue under `ai`, whose
//! foreground is ink) and `|delta|` to one decimal with `%`. Zero has no arrow.

use horizon_core::sp;
use crate::text::line;
use gpui::{App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, Tone};

#[derive(IntoElement)]
pub struct DeltaPill {
    value: Option<SharedString>,
    delta: f64,
    tone: Option<Tone>,
}

impl DeltaPill {
    /// The change only (no value).
    pub fn new(delta: f64) -> Self {
        DeltaPill { value: None, delta, tone: None }
    }

    /// The metric value shown before the change.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value = (!value.is_empty()).then_some(value);
        self
    }

    /// Overrides the sign colour.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The tone the change renders in.
    pub fn effective_tone(&self) -> Tone {
        self.tone.unwrap_or(if self.delta == 0. {
            Tone::Neutral
        } else if self.delta > 0. {
            Tone::Success
        } else {
            Tone::Danger
        })
    }

    /// `|delta|` to one decimal, with `%` (JS `toFixed(1)`).
    pub fn percent(&self) -> SharedString {
        format!("{:.1}%", self.delta.abs()).into()
    }
}

impl RenderOnce for DeltaPill {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = self.effective_tone();
        let percent = self.percent();
        let arrow = (self.delta != 0.).then_some(if self.delta > 0. { IconName::ArrowUp } else { IconName::ArrowDown });
        let theme = cx.theme();
        let (xs, mono) = (theme.text.xs, theme.font.mono.clone());
        let colors = tone.colors(theme);
        let (fg, hover, change_fg, ai_hue) = (theme.color.fg, theme.color.hover, colors.fg, colors.hue);
        let value = self.value.map(|value| line(value, xs.size, Some(mono), None, true, window).text_color(fg));
        let percent = line(percent, xs.size, None, Some(FontWeight::MEDIUM), true, window);
        let change = div()
            .flex()
            .items_center()
            .gap(sp(2.))
            .text_color(change_fg)
            .children(arrow.map(|arrow| {
                let icon = Icon::new(arrow).size(sp(12.));
                if tone == Tone::Ai { icon.color(ai_hue) } else { icon.color(change_fg) }
            }))
            .child(percent);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(6.))
            .h(sp(20.))
            .px(sp(8.))
            .rounded_full()
            .bg(hover)
            .whitespace_nowrap()
            .text_size(px(xs.size))
            .line_height(px(xs.line_height))
            .children(value)
            .child(change)
    }
}
