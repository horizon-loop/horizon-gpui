//! `Timeline` (web `data/Timeline.tsx`; GPUIX `data/Timeline.tsx`): a vertical event list on a 1px rail. Nodes show
//! status; the active node pulses.
//!
//! Web: `li` = `relative flex gap-3 pb-5 last:pb-0`; the rail `absolute left-2 top-4 bottom-0 w-px -translate-x-1/2
//! bg-hz-line` (left 7.5px); the node `mt-0.5 size-4 rounded-full` (done `success`, error `danger`, active `accent`
//! with `hz-animate-ring-pulse`, pending `surface` with a `ring-1 line-strong`); the glyph a 10px icon in `on-fill`;
//! title `text-hz-md font-medium` (pending `fg-muted`), time `font-hz-mono text-hz-xs hz-tabular fg-subtle` on the
//! title's baseline, description `text-hz-sm fg-muted`.
//!
//! The pulse (`box-shadow: 0 0 0 0 → 6px`, accent 45% → transparent, 1.6s ease-out, forever) runs in an isolated
//! cached view behind the node ([`horizon_core::motion::isolated`]), so its frames re-render only that 28px view and
//! its ancestors. [`Timeline::animated`] (default true, as the web) turns it off; reduced motion shows no ring.
//! Not ported: the mount `hz-animate-slide-up` stagger (a one-off entrance).

use horizon_core::sp;
use crate::util::tabular;
use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, FontWeight, Hsla, IntoElement, ParentElement, Refineable, Render,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::motion;
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;
use std::time::Duration;

/// Web `TimelineItem["status"]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimelineStatus {
    Done,
    Active,
    #[default]
    Pending,
    Error,
}

impl TimelineStatus {
    /// Spoken status (web `lib/stepStatus.ts`).
    pub fn text(self) -> &'static str {
        match self {
            TimelineStatus::Done => "Completed",
            TimelineStatus::Active => "In progress",
            TimelineStatus::Pending => "Pending",
            TimelineStatus::Error => "Failed",
        }
    }
}

/// One event (web `TimelineItem`).
#[derive(Clone, Debug)]
pub struct TimelineItem {
    pub id: SharedString,
    pub title: SharedString,
    pub time: Option<SharedString>,
    pub description: Option<SharedString>,
    pub status: TimelineStatus,
    /// Overrides the status glyph.
    pub icon: Option<IconName>,
}

impl TimelineItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        TimelineItem { id: id.into(), title: title.into(), time: None, description: None, status: TimelineStatus::Pending, icon: None }
    }

    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        self.time = Some(time.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn status(mut self, status: TimelineStatus) -> Self {
        self.status = status;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

#[derive(IntoElement)]
pub struct Timeline {
    id: SharedString,
    items: Vec<TimelineItem>,
    animated: bool,
    style: StyleRefinement,
}

impl Timeline {
    /// `id` keys the active node's pulse view: unique among sibling timelines.
    pub fn new(id: impl Into<SharedString>, items: impl IntoIterator<Item = TimelineItem>) -> Self {
        Timeline { id: id.into(), items: items.into_iter().collect(), animated: true, style: StyleRefinement::default() }
    }

    /// The active node's ring pulse. Default true (web); false paints the node at rest, 0 frames.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl Styled for Timeline {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

const NODE: f32 = 16.;
/// Pulse ring reach (`0 0 0 6px`).
const REACH: f32 = 6.;

/// The active node's growing, fading ring: a transparent 16px circle whose spread shadow animates 0 → 6px.
struct Pulse {
    color: Hsla,
}

impl Render for Pulse {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = self.color;
        let circle = div().absolute().top(px(REACH)).left(px(REACH)).size(px(NODE)).rounded_full();
        if motion::reduced(cx) {
            return circle.into_any_element();
        }
        circle
            .with_animation(
                "pulse",
                Animation::new(Duration::from_millis(1600)).repeat().with_easing(|t| 1. - (1. - t).powi(3)),
                move |circle, t| {
                    circle.shadow(vec![BoxShadow {
                        color: color.opacity(0.45 * (1. - t)),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(REACH * t),
                        inset: false,
                    }])
                },
            )
            .into_any_element()
    }
}

impl RenderOnce for Timeline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.items.len();
        let mut rows = Vec::with_capacity(count);
        for (i, item) in self.items.into_iter().enumerate() {
            let pulse = (self.animated && item.status == TimelineStatus::Active).then(|| {
                let color = cx.theme().color.accent;
                let style = StyleRefinement::default().absolute().top(px(-REACH)).left(px(-REACH)).size(px(NODE + 2. * REACH));
                let id = gpui::ElementId::NamedChild(std::sync::Arc::new(self.id.clone().into()), item.id.clone());
                motion::isolated(id, style, window, cx, |_| Pulse { color }, |view: &mut Pulse| {
                    let changed = view.color != color;
                    view.color = color;
                    changed
                })
            });
            let theme = cx.theme();
            let c = &theme.color;
            let (md, sm, xs) = (theme.text.md, theme.text.sm, theme.text.xs);
            let mono = theme.font.mono.clone();
            let last = i + 1 == count;
            let status = item.status;
            let fill = match status {
                TimelineStatus::Done => c.success,
                TimelineStatus::Active => c.accent,
                TimelineStatus::Error => c.danger,
                TimelineStatus::Pending => c.surface,
            };
            let glyph = item.icon.or(match status {
                TimelineStatus::Done => Some(IconName::Check),
                TimelineStatus::Error => Some(IconName::Close),
                _ => None,
            });
            let node = div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(fill)
                .when(status == TimelineStatus::Pending, |this| {
                    this.shadow(vec![BoxShadow {
                        color: c.line_strong,
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(1.),
                        inset: false,
                    }])
                })
                .children(glyph.map(|glyph| Icon::new(glyph).size(sp(10.)).stroke(2.4).color(c.on_fill)));
            let slot = div().relative().flex_none().mt(sp(2.)).size(px(NODE)).children(pulse).child(node);

            let title_fg = if status == TimelineStatus::Pending { c.fg_muted } else { c.fg };
            let heading = div()
                .flex()
                .items_start()
                .justify_between()
                .gap(sp(12.))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(md.size))
                        .line_height(px(md.line_height))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(title_fg)
                        .child(web_text(item.title)),
                )
                .children(item.time.map(|time| {
                    // Baseline of `text-md` (Inter 14/20) ≈ 15.1px, of mono `text-xs` (11/14) ≈ 11px: 4px down.
                    div()
                        .flex_none()
                        .mt(sp(4.))
                        .font_family(mono)
                        .font_features(tabular())
                        .text_size(px(xs.size))
                        .line_height(px(xs.line_height))
                        .text_color(c.fg_subtle)
                        .child(web_text(time))
                }));
            let content = div().flex().flex_col().flex_1().min_w_0().child(heading).children(item.description.map(|description| {
                div()
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .text_color(c.fg_muted)
                    .child(web_text(description))
            }));

            rows.push(
                div()
                    .id(item.id)
                    .relative()
                    .flex()
                    .gap(sp(12.))
                    .when(!last, |this| {
                        this.pb(sp(20.)).child(div().absolute().left(px(7.5)).top(px(NODE)).bottom_0().w(px(1.)).bg(c.line))
                    })
                    .child(slot)
                    .child(content),
            );
        }
        let mut root = div().relative().flex().flex_col();
        root.style().refine(&self.style);
        root.children(rows)
    }
}
