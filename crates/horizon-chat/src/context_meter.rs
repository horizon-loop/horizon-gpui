//! `ContextMeter` (web `ai/ContextMeter.tsx`, GPUIX `ai/ContextMeter.tsx`): context window usage as a segmented bar
//! by category, a "used / limit" label that turns warning from 80% and danger from 95%, and a legend. `compact`: a
//! 16px ring with the percentage; the full meter opens in a `HoverCard` above it.
//!
//! Segment widths transition over 260 ms (web `transition: width 260ms var(--hz-ease-out)`; frames only while one
//! moves, none under reduced motion). GPUI clips to rectangles, not to the track's rounded ends, so the segments
//! touching an end round their own outer corners.
//!
//! Web demo content (a bare `<ContextMeter />`) is not built in: callers pass `used`, `limit` and `breakdown`.

use horizon_core::sp;
use crate::look::tabular;
use crate::types::format_tokens;
use gpui::{
    App, Corners, ElementId, FontFeatures, Hsla, InteractiveElement, IntoElement, ParentElement, Refineable,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder, px, relative,
};
use horizon_core::components::text::web_text;
use horizon_core::infra::anchor::Side;
use horizon_core::interaction;
use horizon_core::surface::round_corners;
use horizon_core::prelude::*;
use horizon_feedback::{ProgressRing, ProgressTone, tween_value};
use horizon_overlays::HoverCard;
use std::rc::Rc;

/// One category of the context: a segment of the bar and a legend entry (web `ContextBreakdown`).
#[derive(Clone, Debug, PartialEq)]
pub struct ContextBreakdown {
    pub label: SharedString,
    pub tokens: u64,
    /// Web `cat-1..6`.
    pub tone: CatColor,
}

impl ContextBreakdown {
    pub fn new(label: impl Into<SharedString>, tokens: u64, tone: CatColor) -> Self {
        ContextBreakdown { label: label.into(), tokens, tone }
    }
}

/// How full the window is (web `levelOf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Ok,
    Warn,
    Full,
}

impl Level {
    fn of(pct: f64) -> Level {
        if pct >= 95. {
            Level::Full
        } else if pct >= 80. {
            Level::Warn
        } else {
            Level::Ok
        }
    }

    /// Web `LEVEL_TEXT`.
    fn color(self, theme: &Theme) -> Hsla {
        match self {
            Level::Ok => theme.color.fg_muted,
            Level::Warn => theme.color.warning_fg,
            Level::Full => theme.color.danger_fg,
        }
    }

    /// Web `RING_TONE`.
    fn ring(self) -> ProgressTone {
        match self {
            Level::Ok => ProgressTone::Ink,
            Level::Warn => ProgressTone::Warning,
            Level::Full => ProgressTone::Danger,
        }
    }
}

/// Track height (web `h-2`).
const TRACK_H: f32 = 8.;

/// See the module docs.
#[derive(IntoElement)]
pub struct ContextMeter {
    id: ElementId,
    used: u64,
    limit: u64,
    breakdown: Option<Rc<[ContextBreakdown]>>,
    compact: bool,
    default_open: bool,
    style: StyleRefinement,
}

impl ContextMeter {
    /// Nothing used, no limit, no breakdown. `id` keys the segment transitions and, compact, the hover card.
    pub fn new(id: impl Into<ElementId>) -> Self {
        ContextMeter {
            id: id.into(),
            used: 0,
            limit: 0,
            breakdown: None,
            compact: false,
            default_open: false,
            style: StyleRefinement::default(),
        }
    }

    pub fn used(mut self, tokens: u64) -> Self {
        self.used = tokens;
        self
    }

    /// The context window size; 0 (default) shows only the used count.
    pub fn limit(mut self, tokens: u64) -> Self {
        self.limit = tokens;
        self
    }

    /// What the tokens are spent on. Without it, `used` draws one "Used" segment in `cat-1`.
    pub fn breakdown(mut self, breakdown: impl IntoIterator<Item = ContextBreakdown>) -> Self {
        self.breakdown = Some(breakdown.into_iter().collect());
        self
    }

    /// A 16px ring with the percentage; the full meter opens in a hover card above it.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Compact: opens the breakdown card at first render (docs, mocks).
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
}

impl Styled for ContextMeter {
    /// Styles the meter's root, or in `compact` mode the trigger.
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What both the inline meter and the hover card draw.
#[derive(Clone)]
struct Meter {
    id: ElementId,
    used: u64,
    limit: u64,
    parts: Rc<[ContextBreakdown]>,
}

impl Meter {
    fn pct(&self) -> f64 {
        if self.limit > 0 { self.used as f64 / self.limit as f64 * 100. } else { 0. }
    }

    fn label(&self) -> String {
        if self.limit > 0 {
            format!("{} / {} tokens", format_tokens(self.used as f64), format_tokens(self.limit as f64))
        } else {
            format!("{} tokens", format_tokens(self.used as f64))
        }
    }

    /// The full meter: header, segmented bar, legend.
    fn render(&self, style: Option<&StyleRefinement>, window: &mut Window, cx: &mut App) -> gpui::Div {
        let scale = if self.limit > 0 { self.limit } else { self.used.max(1) } as f32;
        // Segment widths (fractions of the track) before the theme borrow: transitions need `&mut App`.
        let widths: Vec<f32> = self
            .parts
            .iter()
            .map(|p| {
                let target = (p.tokens as f32 / scale).min(1.);
                tween_value((self.id.clone(), p.label.clone()), target, window, cx)
            })
            .collect();
        let tones: Vec<Hsla> = self.parts.iter().map(|p| p.tone.color(cx)).collect();

        let theme = cx.theme();
        let c = &theme.color;
        let (sm, xs) = (theme.text.sm, theme.text.xs);
        let level = Level::of(self.pct());
        let r = TRACK_H / 2.;

        // A segment touching the track's right end (the cumulative widths reach it) rounds its right corners.
        let mut reach = 0.;
        let segments = widths.iter().zip(&tones).zip(self.parts.iter()).enumerate().map(|(i, ((&w, &color), part))| {
            reach += w;
            let corners = Corners {
                top_left: i == 0,
                bottom_left: i == 0,
                top_right: reach >= 0.999,
                bottom_right: reach >= 0.999,
            };
            let label = part.label.clone();
            round_corners(div().h_full().w(relative(w)).bg(color), r, corners)
                .debug_selector(move || format!("hz-context-segment-{label}"))
        });

        let mut root =
            div().debug_selector(|| "hz-context-meter".into()).flex().flex_col().w_full().min_w_0().gap(sp(8.));
        if let Some(style) = style {
            root.style().refine(style);
        }
        root.child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(sp(12.))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .child(div().text_color(c.fg_muted).child(web_text("Context")))
                .child(div().font_features(tabular()).text_color(level.color(theme)).child(web_text(self.label()))),
        )
        .child(
            div()
                .flex()
                .h(px(TRACK_H))
                .w_full()
                // web: gap-px
                .gap(sp(1.))
                .overflow_hidden()
                .rounded(px(r))
                .bg(c.hover_2)
                .children(segments.collect::<Vec<_>>()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(sp(12.))
                .gap_y(sp(4.))
                .text_size(px(xs.size))
                .line_height(px(xs.line_height))
                .text_color(c.fg_muted)
                .children(self.parts.iter().zip(&tones).map(|(p, &color)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(sp(6.))
                        .child(div().flex_none().size(sp(8.)).rounded_full().bg(color))
                        .child(exact_text(p.label.clone(), xs.size, None, window))
                        .child(
                            exact_text(format_tokens(p.tokens as f64).into(), xs.size, Some(tabular()), window)
                                .text_color(c.fg_subtle),
                        )
                })),
        )
    }
}

/// One line of `text` boxed at its exact shaped width (GPUI ceils text widths to whole px; CSS keeps the fraction,
/// and the legend wraps one item early when every entry is a px wider). Optional font features (tabular figures).
fn exact_text(text: SharedString, size: f32, features: Option<FontFeatures>, window: &mut Window) -> gpui::Div {
    let mut style = window.text_style();
    if let Some(features) = &features {
        style.font_features = features.clone();
    }
    let run = style.to_run(text.len());
    let width = window.text_system().shape_line(text.clone(), px(size), &[run], None).width;
    div()
        .flex_none()
        .w(width)
        .whitespace_nowrap()
        .when_some(features, |this, features| this.font_features(features))
        .child(web_text(text))
}

impl RenderOnce for ContextMeter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let parts = match self.breakdown {
            Some(parts) => parts,
            None if self.used > 0 => Rc::from([ContextBreakdown::new("Used", self.used, CatColor::Cat1)]),
            None => Rc::from([]),
        };
        let meter = Meter { id: self.id.clone(), used: self.used, limit: self.limit, parts };
        if !self.compact {
            return meter.render(Some(&self.style), window, cx).into_any_element();
        }

        let pct = meter.pct();
        let trigger_id: ElementId = (self.id.clone(), "trigger").into();
        let focus = interaction::focus(&trigger_id, window, cx);
        let theme = cx.theme();
        let level = Level::of(pct);
        let sm = theme.text.sm;
        let mut trigger = div()
            .id(trigger_id)
            .debug_selector(|| "hz-context-meter-trigger".into())
            .track_focus(&focus.handle)
            .relative()
            .flex()
            .items_center()
            .gap(sp(6.))
            .h(sp(24.))
            .px(sp(6.))
            .rounded_full()
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(level.color(theme));
        trigger.style().refine(&self.style);
        let trigger = trigger
            .child(
                ProgressRing::new((self.id.clone(), "ring"))
                    .value(pct as f32)
                    .size(16.)
                    .stroke(2.)
                    .tone(level.ring())
                    .empty(),
            )
            .child(div().font_features(tabular()).child(web_text(format!("{}%", pct.round() as i64))))
            .when(focus.visible, |this| this.child(interaction::focus_ring(12., theme.color.focus_ring)));

        HoverCard::new((self.id, "card"), move |window, cx| meter.render(None, window, cx))
            .side(Side::Top)
            .default_open(self.default_open)
            .trigger(trigger)
            .into_any_element()
    }
}
