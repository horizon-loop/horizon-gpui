//! `StatusDot`: 8px status indicator with an optional label (web `data/StatusDot.tsx`).
//!
//! Web: `inline-flex items-center gap-1.5`; dot `size-2 rounded-full` in the tone fill (idle: `fg-subtle`); label
//! `text-hz-sm text-hz-fg-muted`. Live statuses (running, ai, syncing) with `pulse` run `hz-animate-ring-pulse`: a
//! box-shadow ring growing 0 → 6px while its colour fades from 45% of the dot colour to transparent, 1.6s
//! `--hz-ease-out`, forever.
//!
//! The pulse animates, so it is its own isolated cached view ([`horizon_core::motion::isolated`], 20px square centred
//! on the dot): its frames re-render that view and its ancestors, never the dot's siblings. Under reduced motion it is
//! not rendered at all (0 frames), as on the web, where the ring ends transparent.

use horizon_core::sp;
use crate::paint::{ai_fill, ease_out};
use crate::text::line;
use gpui::{
    Animation, AnimationExt, App, Context, ElementId, Hsla, IntoElement, ParentElement, Render, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, px,
};
use horizon_core::{ActiveTheme, Theme, Tone, motion};
use std::time::Duration;

/// Web `status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DotStatus {
    Idle,
    #[default]
    Running,
    Success,
    Warning,
    Error,
    Ai,
    /// The amber working state (StatusPill's syncing hue).
    Syncing,
}

impl DotStatus {
    pub const ALL: [DotStatus; 7] =
        [Self::Running, Self::Success, Self::Warning, Self::Error, Self::Ai, Self::Syncing, Self::Idle];

    /// The web status name (also the dot's default element id).
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Ai => "ai",
            Self::Syncing => "syncing",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Idle => Tone::Neutral,
            Self::Running => Tone::Accent,
            Self::Success => Tone::Success,
            Self::Warning | Self::Syncing => Tone::Warning,
            Self::Error => Tone::Danger,
            Self::Ai => Tone::Ai,
        }
    }

    /// Only these pulse.
    pub fn is_live(self) -> bool {
        matches!(self, Self::Running | Self::Ai | Self::Syncing)
    }

    /// The dot colour: the tone fill; idle is a quiet `fg-subtle`, not the neutral `ink` fill.
    pub fn color(self, theme: &Theme) -> Hsla {
        match self {
            Self::Idle => theme.color.fg_subtle,
            _ => self.tone().colors(theme).fill,
        }
    }
}

#[derive(IntoElement)]
pub struct StatusDot {
    status: DotStatus,
    pulse: bool,
    label: Option<SharedString>,
    id: Option<ElementId>,
}

impl StatusDot {
    /// Pulsing (live statuses only), no label.
    pub fn new(status: DotStatus) -> Self {
        StatusDot { status, pulse: true, label: None, id: None }
    }

    /// Pulsing ring; only live statuses (running, ai, syncing) animate. Default true.
    pub fn pulse(mut self, pulse: bool) -> Self {
        self.pulse = pulse;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Keys the pulse's animated view. Default: the label, else the status name, which is unique among the dots of
    /// one row; set this when two pulsing dots with the same label share a parent.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Whether this dot animates now (live, pulse on, motion not reduced).
    pub fn animates(&self, cx: &App) -> bool {
        self.pulse && self.status.is_live() && !motion::reduced(cx)
    }
}

/// Web `hz-ring-pulse`: 1.6s, ring spread 0 → 6px.
const PULSE: Duration = Duration::from_millis(1600);
const SPREAD: f32 = 6.;
const DOT: f32 = 8.;

struct PulseView {
    color: Hsla,
}

impl Render for PulseView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let color = self.color;
        div()
            .absolute()
            .rounded_full()
            .with_animation("ring-pulse", Animation::new(PULSE).repeat(), move |ring, t| {
                let e = ease_out(t);
                let spread = SPREAD * e;
                ring.left(px(SPREAD - spread))
                    .top(px(SPREAD - spread))
                    .size(px(DOT + 2. * spread))
                    .bg(color.opacity(0.45 * (1. - e)))
            })
    }
}

impl RenderOnce for StatusDot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let animates = self.animates(cx);
        let theme = cx.theme();
        let color = self.status.color(theme);
        let (sm, fg_muted) = (theme.text.sm, theme.color.fg_muted);
        let id = self.id.unwrap_or_else(|| match &self.label {
            Some(label) => ElementId::Name(label.clone()),
            None => ElementId::Name(self.status.name().into()),
        });
        let pulse = animates.then(|| {
            let style = StyleRefinement::default()
                .absolute()
                .left(px(-SPREAD))
                .top(px(-SPREAD))
                .size(px(DOT + 2. * SPREAD));
            motion::isolated((id, "pulse"), style, window, cx, |_| PulseView { color }, |view: &mut PulseView| {
                let changed = view.color != color;
                view.color = color;
                changed
            })
        });
        // `ai`'s fill is the AI gradient (`bg-hz-ai`); its pulse ring takes `ai-2` (`TONE_TEXT.ai`).
        let fill: Vec<gpui::Div> = match self.status {
            DotStatus::Ai => {
                let theme = cx.theme();
                ai_fill(theme).into_iter().map(|layer| layer.rounded_full()).collect()
            }
            _ => vec![div().absolute().inset_0().rounded_full().bg(color)],
        };
        let dot = div().relative().flex_none().size(px(DOT)).children(pulse).children(fill);
        let label = self.label.map(|label| {
            line(label, sm.size, None, None, false, window)
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .text_color(fg_muted)
        });
        div().flex().items_center().gap(sp(6.)).child(dot).children(label)
    }
}
