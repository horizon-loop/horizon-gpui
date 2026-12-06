//! `Counter`: compact count bubble for tabs, lists and notifications (web `data/Counter.tsx`).
//!
//! Web: `inline-flex h-4 min-w-4 shrink-0 items-center justify-center rounded-full px-1 text-[10px] font-semibold
//! leading-none hz-tabular`; neutral = `TONE_TINT.neutral` (hover-2 / fg-muted), accent and danger = solid tone fill
//! with fill text. Counts above `max` read `<max>+`.

use horizon_core::sp;
use crate::text::line;
use gpui::{App, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px};
use horizon_core::{ActiveTheme, Tone};

#[derive(IntoElement)]
pub struct Counter {
    count: u64,
    max: u64,
    tone: Tone,
}

impl Counter {
    /// Neutral, `max` 99 (the web defaults).
    pub fn new(count: u64) -> Self {
        Counter { count, max: 99, tone: Tone::Neutral }
    }

    /// Counts above this show as `<max>+`.
    pub fn max(mut self, max: u64) -> Self {
        self.max = max;
        self
    }

    /// Web tones are neutral (soft tint), accent and danger (solid fills); any other tone renders as its solid fill.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The label the bubble shows.
    pub fn label(&self) -> SharedString {
        if self.count > self.max { format!("{}+", self.max).into() } else { self.count.to_string().into() }
    }
}

impl RenderOnce for Counter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label();
        let text = line(label, 10., None, Some(FontWeight::SEMIBOLD), true, window);
        let tone = self.tone.colors(cx.theme());
        let (bg, fg) = match self.tone {
            Tone::Neutral => (tone.tint, tone.tint_fg),
            _ => (tone.fill, tone.fill_fg),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(sp(16.))
            .min_w(sp(16.))
            .px(sp(4.))
            .rounded_full()
            .bg(bg)
            .text_color(fg)
            .text_size(px(10.))
            .line_height(px(10.))
            .child(text)
    }
}
