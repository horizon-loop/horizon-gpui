//! `TokenUsage` (web `ai/TokenUsage.tsx`, GPUIX `ai/TokenUsage.tsx`): spend and token totals for a period in a
//! `Card`: the cost, a budget bar (warning from 80%), input / output / cached totals and a neutral trend sparkline.
//!
//! Web demo content (a bare `<TokenUsage />`) is not built in: callers pass the values; an unset value shows "—".

use horizon_core::sp;
use crate::look::tabular;
use crate::types::format_tokens;
use gpui::{
    App, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::components::text::web_text;
use horizon_core::prelude::*;
use horizon_data::Sparkline;
use horizon_feedback::{ProgressBar, ProgressTone};
use std::sync::Arc;

/// Web `hz-caps` letter-spacing (0.12em); each caps label here appears once per card.
const CAPS_TRACKING: f32 = 0.12;
/// Web `max-w-sm`.
const MAX_WIDTH: f32 = 384.;

/// See the module docs.
#[derive(IntoElement)]
pub struct TokenUsage {
    id: ElementId,
    input: Option<u64>,
    output: Option<u64>,
    cached: Option<u64>,
    cost: Option<f64>,
    currency: SharedString,
    period: Option<SharedString>,
    history: Arc<[f32]>,
    budget: Option<f64>,
    style: StyleRefinement,
}

impl TokenUsage {
    /// Every value unset ("—"), currency USD, no budget bar, no trend. `id` keys the card and its budget bar.
    pub fn new(id: impl Into<ElementId>) -> Self {
        TokenUsage {
            id: id.into(),
            input: None,
            output: None,
            cached: None,
            cost: None,
            currency: "USD".into(),
            period: None,
            history: Arc::from([]),
            budget: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn input(mut self, tokens: u64) -> Self {
        self.input = Some(tokens);
        self
    }

    pub fn output(mut self, tokens: u64) -> Self {
        self.output = Some(tokens);
        self
    }

    pub fn cached(mut self, tokens: u64) -> Self {
        self.cached = Some(tokens);
        self
    }

    /// Spend in `currency`.
    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }

    /// ISO currency code (default "USD"). Codes without a known symbol show as "CODE 0.00".
    pub fn currency(mut self, currency: impl Into<SharedString>) -> Self {
        self.currency = currency.into();
        self
    }

    /// The card description ("Today", "This week").
    pub fn period(mut self, period: impl Into<SharedString>) -> Self {
        self.period = Some(period.into());
        self
    }

    /// Per-day totals for the trend; fewer than two points hide it.
    pub fn history(mut self, history: impl Into<Arc<[f32]>>) -> Self {
        self.history = history.into();
        self
    }

    /// Spending limit in `currency`. 0 hides the budget bar; the bar turns warning from 80%.
    pub fn budget(mut self, budget: f64) -> Self {
        self.budget = Some(budget);
        self
    }
}

impl Styled for TokenUsage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Web `Intl.NumberFormat("en-US", { style: "currency", currency })`, for the codes en-US gives a symbol (and JPY
/// without minor units); any other code formats as `"CODE 1,234.50"` (en-US puts a no-break space after the code).
fn format_money(value: f64, currency: &str) -> String {
    let (prefix, digits) = match currency {
        "USD" => ("$", 2),
        "EUR" => ("€", 2),
        "GBP" => ("£", 2),
        "JPY" => ("¥", 0),
        "INR" => ("₹", 2),
        "CAD" => ("CA$", 2),
        "AUD" => ("A$", 2),
        "CNY" => ("CN¥", 2),
        code => {
            let sign = if value < 0. { "-" } else { "" };
            return format!("{sign}{code}\u{a0}{}", grouped(value.abs(), 2));
        }
    };
    let sign = if value < 0. { "-" } else { "" };
    format!("{sign}{prefix}{}", grouped(value.abs(), digits))
}

/// `value` with `digits` decimals and comma thousands separators.
fn grouped(value: f64, digits: usize) -> String {
    let fixed = format!("{value:.digits$}");
    let (int, frac) = fixed.split_once('.').map_or((fixed.as_str(), None), |(i, f)| (i, Some(f)));
    let mut out = String::with_capacity(fixed.len() + int.len() / 3);
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }
    out
}

fn caps(label: &'static str, color: gpui::Hsla) -> Text {
    Text::new(label).size(TextSize::Xs).caps().tracking(CAPS_TRACKING).color(color)
}

impl RenderOnce for TokenUsage {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let (subtle, fg) = (c.fg_subtle, c.fg);
        let (xl2, md) = (theme.text.xxl, theme.text.md);

        let budget = self.budget.filter(|budget| *budget > 0.);
        let ratio = match (budget, self.cost) {
            (Some(budget), Some(cost)) => cost / budget,
            _ => 0.,
        };
        let cost = self.cost.map_or_else(|| "—".to_string(), |cost| format_money(cost, &self.currency));
        let stats = [("Input", self.input), ("Output", self.output), ("Cached", self.cached)];

        let mut card = Card::new(self.id.clone()).title("Token usage").w_full().max_w(px(MAX_WIDTH));
        if let Some(period) = self.period {
            card = card.description(period);
        }
        card.style().refine(&self.style);
        card.child(
            div().flex().flex_col().gap(sp(4.)).child(caps("Cost", subtle)).child(
                div()
                    .text_size(px(xl2.size))
                    .line_height(px(xl2.line_height))
                    .font_weight(FontWeight::SEMIBOLD)
                    .font_features(tabular())
                    .text_color(fg)
                    .child(web_text(cost)),
            ),
        )
        .when_some(budget, |card, budget| {
            card.child(
                div().debug_selector(|| "hz-token-usage-budget".into()).child(
                    ProgressBar::new((self.id.clone(), "budget"))
                        .value(self.cost.unwrap_or(0.) as f32)
                        .max(budget as f32)
                        .tone(if ratio >= 0.8 { ProgressTone::Warning } else { ProgressTone::Ink })
                        .label(format!("Budget {}", format_money(budget, &self.currency))),
                ),
            )
        })
        .child(div().grid().grid_cols(3).gap(sp(8.)).children(stats.map(|(label, tokens)| {
            div().flex().flex_col().gap(sp(2.)).min_w_0().child(caps(label, subtle)).child(
                div()
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .font_weight(FontWeight::MEDIUM)
                    .font_features(tabular())
                    .text_color(fg)
                    .child(web_text(tokens.map_or_else(|| "—".to_string(), |n| format_tokens(n as f64)))),
            )
        })))
        .when(self.history.len() > 1, |card| {
            card.child(
                div()
                    .debug_selector(|| "hz-token-usage-trend".into())
                    .child(Sparkline::new(self.history).tone(Tone::Neutral).fill_width().height(36.)),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::format_money;

    #[test]
    fn money_matches_intl_en_us() {
        assert_eq!(format_money(18.42, "USD"), "$18.42");
        assert_eq!(format_money(7.86, "EUR"), "€7.86");
        assert_eq!(format_money(1234.5, "USD"), "$1,234.50");
        assert_eq!(format_money(1_234_567., "JPY"), "¥1,234,567");
        assert_eq!(format_money(3., "CHF"), "CHF\u{a0}3.00");
        assert_eq!(format_money(-2.5, "USD"), "-$2.50");
    }
}
