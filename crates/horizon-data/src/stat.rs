//! `Stat`: a headline metric, caps label, large value, optional change pill and trend (web `data/Stat.tsx`).
//!
//! Web: `flex flex-col gap-2`; header `flex items-center gap-1.5 hz-caps text-hz-xs text-hz-fg-subtle` (icon 14px,
//! label truncated); value row `flex items-baseline gap-2`: value `text-hz-2xl font-semibold text-hz-fg hz-tabular`,
//! unit `text-hz-sm text-hz-fg-muted`, a [`DeltaPill`] (no value) pushed right; then a fluid [`Sparkline`] (32px)
//! coloured by `tone`, else by the delta's sign.
//!
//! GPUI's flex has no text baselines, so the value row aligns its items' first baselines by hand: each item is offset
//! from the row top by `value baseline - item baseline`, computed from the bundled fonts' ascent and descent.

use horizon_core::sp;
use crate::delta_pill::DeltaPill;
use crate::sparkline::Sparkline;
use crate::text::{Ink, caps, line, tabular};
use gpui::{
    App, Font, FontStyle, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
    px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, Tone};
use std::sync::Arc;

/// Web `hz-caps` letter-spacing.
const CAPS_TRACKING: f32 = 0.12;

#[derive(IntoElement)]
pub struct Stat {
    label: SharedString,
    value: SharedString,
    delta: Option<f64>,
    unit: Option<SharedString>,
    spark: Option<Arc<[f32]>>,
    tone: Option<Tone>,
    icon: Option<IconName>,
}

impl Stat {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Stat { label: label.into(), value: value.into(), delta: None, unit: None, spark: None, tone: None, icon: None }
    }

    /// Percentage change, shown as a [`DeltaPill`].
    pub fn delta(mut self, delta: f64) -> Self {
        self.delta = Some(delta);
        self
    }

    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    /// Trend series (shown when it has two or more points).
    pub fn spark(mut self, data: impl Into<Arc<[f32]>>) -> Self {
        self.spark = Some(data.into());
        self
    }

    /// Colours the sparkline and the delta. Default: the delta's sign.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The sparkline's tone.
    pub fn spark_tone(&self) -> Tone {
        self.tone.unwrap_or(if self.delta.unwrap_or(0.) >= 0. { Tone::Success } else { Tone::Danger })
    }
}

/// Distance from the top of a `line_height` line box to the baseline of `font` at `size`, as GPUI's line painter
/// places it (the glyph box, ascent + descent, centred in the line). `TextSystem::descent` is the font's raw metric,
/// negative on macOS (font-kit), while line layouts carry it positive (gpui-pre-macos `text_system.rs:557`); `abs`
/// covers both.
fn baseline(font: &Font, size: f32, line_height: f32, window: &Window) -> f32 {
    let ts = window.text_system();
    let id = ts.resolve_font(font);
    let (ascent, descent) = (f32::from(ts.ascent(id, px(size))), f32::from(ts.descent(id, px(size))).abs());
    (line_height - ascent - descent) / 2. + ascent
}

impl RenderOnce for Stat {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let spark_tone = self.spark_tone();
        let theme = cx.theme();
        let (xs, sm, xxl) = (theme.text.xs, theme.text.sm, theme.text.xxl);
        let (sans, mono) = (theme.font.sans.clone(), theme.font.mono.clone());
        let c = &theme.color;
        let (fg, fg_muted, fg_subtle) = (c.fg, c.fg_muted, c.fg_subtle);
        let font = |weight: FontWeight| Font {
            family: sans.clone(),
            features: tabular(),
            fallbacks: None,
            weight,
            style: FontStyle::Normal,
        };

        let value_base = baseline(&font(FontWeight::SEMIBOLD), xxl.size, xxl.line_height, window);
        let unit_top = (value_base - baseline(&font(FontWeight::NORMAL), sm.size, sm.line_height, window)).round();
        // DeltaPill (20px tall): an inline-flex box's baseline is its first item's. With an arrow that is the 12px
        // svg, which has no baseline, so its bottom edge counts (centred: 16px from the pill top); without one, the
        // text baseline of the centred xs line. Measured on the web: pill top 9px / 11px below the value's top.
        let pill_base = match self.delta {
            Some(delta) if delta != 0. => 16.,
            _ => (20. - xs.line_height) / 2. + baseline(&font(FontWeight::MEDIUM), xs.size, xs.line_height, window),
        };
        let pill_top = (value_base - pill_base).round();

        let label = caps(&self.label, xs.size, xs.line_height, CAPS_TRACKING, mono, Ink::Solid(fg_subtle), window);
        let header = div()
            .flex()
            .items_center()
            .gap(sp(6.))
            .h(px(xs.line_height))
            .text_color(fg_subtle)
            .children(self.icon.map(|icon| Icon::new(icon).size(sp(14.)).color(fg_subtle)))
            .child(div().min_w_0().overflow_hidden().child(label));

        let value = line(self.value, xxl.size, None, Some(FontWeight::SEMIBOLD), true, window)
            .text_color(fg)
            .text_size(px(xxl.size))
            .line_height(px(xxl.line_height));
        let unit = self.unit.map(|unit| {
            div()
                .mt(sp(unit_top))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .text_color(fg_muted)
                .child(web_text(unit))
        });
        let pill = self.delta.map(|delta| {
            let pill = DeltaPill::new(delta);
            let pill = match self.tone {
                Some(tone) => pill.tone(tone),
                None => pill,
            };
            div().ml_auto().mt(sp(pill_top)).child(pill)
        });
        let row = div().flex().items_start().gap(sp(8.)).child(value).children(unit).children(pill);

        let spark = self
            .spark
            .filter(|data| data.len() > 1)
            .map(|data| Sparkline::new(data).fill_width().tone(spark_tone));

        div().flex().flex_col().gap(sp(8.)).child(header).child(row).children(spark)
    }
}
