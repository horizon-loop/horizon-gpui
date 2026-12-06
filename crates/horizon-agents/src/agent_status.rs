//! `AgentStatus` (web `ai/AgentStatus.tsx`, GPUIX `ai/AgentStatus.tsx`): the agent's live state as an avatar with a
//! state ring, its name, a status label, what it is doing, and elapsed time.
//!
//! Live states (thinking, acting) ring the bot avatar with the AI glow (`shadow-hz-ai-glow`) and pulse it
//! (`hz-animate-ring-pulse`, 1.6 s, an `ai-2` 45% ring spreading to 6 px and fading), and the label is the AI
//! shimmer. Waiting, error and done put a small badge on the avatar (`ring-2 ring-surface`). Animations live in small
//! isolated views; `animated(false)` or reduced motion shows the resting frame (glow, shimmer at rest) and requests
//! no frames.

use horizon_core::sp;
use horizon_chat::look::{AiLabel, ai_glow, ring, tabular};
use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, Context, ElementId, FontWeight, IntoElement, ParentElement,
    Refineable, Render, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, point, prelude::*, px,
};
use horizon_chat::AgentState;
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName};
use horizon_core::{ActiveTheme, motion};
use horizon_data::{Avatar, AvatarSize};
use std::time::Duration;

/// `mm:ss` (web `mmss`).
pub fn mmss(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

#[derive(IntoElement)]
pub struct AgentStatus {
    id: ElementId,
    state: AgentState,
    name: Option<SharedString>,
    detail: Option<SharedString>,
    elapsed_ms: Option<u64>,
    model: Option<SharedString>,
    compact: bool,
    animated: bool,
    style: StyleRefinement,
}

impl AgentStatus {
    pub fn new(id: impl Into<ElementId>, state: AgentState) -> Self {
        AgentStatus {
            id: id.into(),
            state,
            name: None,
            detail: None,
            elapsed_ms: None,
            model: None,
            compact: false,
            animated: true,
            style: StyleRefinement::default(),
        }
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }

    /// Model id, e.g. "apollo-deep" (not shown when compact).
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// A single 24px row.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Ring pulse and label shimmer while live. Default true; off shows their resting frames (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl Styled for AgentStatus {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Web `hz-ring-pulse`: `0 0 0 0 ai-2 45%` → `0 0 0 6px transparent`, 1.6 s ease-out.
const PULSE: Duration = Duration::from_millis(1600);

struct PulseView;

impl Render for PulseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ai = cx.theme().color.ai_2;
        div().size_full().rounded_full().with_animation(
            "ring-pulse",
            Animation::new(PULSE).repeat().with_easing(gpui::ease_out_quint()),
            move |ring_el, t| {
                ring_el.shadow(vec![BoxShadow {
                    color: ai.opacity(0.45 * (1. - t)),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(6. * t),
                    inset: false,
                }])
            },
        )
    }
}

/// The bot avatar with its state ring and badge.
pub(crate) fn state_avatar(
    id: &ElementId,
    state: AgentState,
    name: SharedString,
    size: AvatarSize,
    animated: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let live = state.is_live();
    let pulse = (live && animated && !motion::reduced(cx)).then(|| {
        let style = StyleRefinement::default().absolute().inset_0();
        motion::isolated((id.clone(), "ring-pulse"), style, window, cx, |_| PulseView, |_| false)
    });
    let theme = cx.theme();
    let c = &theme.color;
    let surface = c.surface;
    let badge = |edge: f32| {
        div()
            .absolute()
            .bottom(px(-2.))
            .right(px(-2.))
            .size(px(edge))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .shadow(vec![ring(2., surface)])
    };
    let badge = match state {
        AgentState::Waiting => Some(badge(10.).bg(c.warning)),
        AgentState::Error => Some(badge(10.).bg(c.danger)),
        AgentState::Done => {
            Some(badge(14.).bg(c.success).child(Icon::new(IconName::Check).size(sp(10.)).color(c.on_fill)))
        }
        _ => None,
    };
    let edge = size.px();
    div()
        .relative()
        .flex_none()
        .size(px(edge))
        .rounded_full()
        .when(live && pulse.is_none(), |this| this.shadow(ai_glow(theme)))
        .children(pulse)
        .child(Avatar::new(name).bot(true).size(size))
        .children(badge)
        .into_any_element()
}

impl RenderOnce for AgentStatus {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let AgentStatus { id, state, name, detail, elapsed_ms, model, compact, animated, style } = self;
        let name = name.unwrap_or_default();
        let size = if compact { AvatarSize::S20 } else { AvatarSize::S32 };
        let avatar = state_avatar(&id, state, name.clone(), size, animated, window, cx);
        let (base_size, base_line) = {
            let t = &cx.theme().text;
            (t.base.size, t.base.line_height)
        };
        let label = if state.is_live() {
            AiLabel::new((id.clone(), "label"), state.label(), base_size, base_line)
                .animated(animated)
                .into_any_element()
        } else {
            let c = cx.theme().color.fg_muted;
            div().flex_none().text_color(c).child(web_text(state.label())).into_any_element()
        };
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let elapsed = elapsed_ms.map(|ms| {
            div()
                .ml_auto()
                .flex_none()
                .text_size(px(t.sm.size))
                .line_height(px(t.sm.line_height))
                .text_color(c.fg_muted)
                .font_features(tabular())
                .child(web_text(mmss(ms)))
        });
        let name_el = div().flex_none().font_weight(FontWeight::MEDIUM).text_color(c.fg).child(web_text(name));

        let mut root = div();
        root.style().refine(&style);
        if compact {
            return root
                .flex()
                .h(sp(24.))
                .items_center()
                .gap(sp(8.))
                .text_size(px(t.base.size))
                .line_height(px(t.base.line_height))
                .child(avatar)
                .child(name_el)
                .child(label)
                .when_some(detail, |this, detail| {
                    this.child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_color(c.fg_muted)
                            .child(web_text(detail)),
                    )
                })
                .children(elapsed)
                .into_any_element();
        }
        root.flex()
            .items_center()
            .gap(sp(12.))
            .child(avatar)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(sp(8.))
                            .text_size(px(t.base.size))
                            .line_height(px(t.base.line_height))
                            .child(name_el)
                            .child(label)
                            .when_some(model.filter(|m| !m.is_empty()), |this, model| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .font_family(theme.font.mono.clone())
                                        .text_size(px(t.xs.size))
                                        .line_height(px(t.xs.line_height))
                                        .text_color(c.fg_muted)
                                        .child(web_text(model)),
                                )
                            })
                            .children(elapsed),
                    )
                    .when_some(detail, |this, detail| {
                        this.child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(px(t.sm.size))
                                .line_height(px(t.sm.line_height))
                                .text_color(c.fg_muted)
                                .child(web_text(detail)),
                        )
                    }),
            )
            .into_any_element()
    }
}
