//! `AgentLiveView` (web `ai/AgentLiveView.tsx`, GPUIX `ai/AgentLiveView.tsx`): a window onto what the agent is doing
//! right now: the screen, a running action log, progress, and Pause, Take over and Stop.
//!
//! Web: a `section` `rounded-hz-window bg-hz-surface shadow-hz-3`, the AI ring while live (thinking, acting), else
//! `ring-1 ring-hz-line`. Header `px-4 py-3 gap-3`: an `AgentStatus` (no model, the task as detail) and, while live, a
//! soft AI `LIVE` badge with a pulsing dot (`hz-live-dot-ai`). A 2px progress bar (AI while live, else ink). Body: a
//! `minmax(0,1fr) 15rem` grid: the frame on the `well` (`p-3`; default a mock browser with a moving cursor), the
//! action log beside a hairline (caps "Action log", entries `text-hz-sm` gap 8, time mono xs subtle; the newest `fg`,
//! the rest `fg-muted`; `max-h-64`, scrolls, follows the newest entry). Footer under a hairline: Pause and Stop
//! (disabled unless working: thinking, acting, waiting), Take over (disabled when done), then the percentage.
//!
//! Animations (status ring and shimmer, progress shimmer, LIVE dot, mock cursor path, skeletons) run in small isolated
//! views; `animated(false)` or reduced motion shows their resting frames and requests no frames. Not ported: the
//! newest entry's `hz-animate-slide-up`.

use horizon_core::sp;
use crate::agent_status::AgentStatus;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ClickEvent, Context, ElementId, IntoElement, ParentElement, Render,
    RenderOnce, ScrollHandle, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px, relative,
};
use horizon_chat::AgentState;
use horizon_chat::look::{Edge, ai_glow, ai_ring_layers, elevation_with_ring, hairline, ring, tabular};
use horizon_core::components::text::web_text;
use horizon_core::components::{Button, Icon, IconName, Text, TextSize};
use horizon_core::{ActiveTheme, Size, Theme, Tone, motion};
use horizon_feedback::{ProgressBar, ProgressSize, ProgressTone, Skeleton, SkeletonRadius};
use std::rc::Rc;
use std::time::Duration;

/// One action log entry.
#[derive(Clone, Debug, PartialEq)]
pub struct LogEntry {
    pub time: SharedString,
    pub text: SharedString,
}

impl LogEntry {
    pub fn new(time: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        LogEntry { time: time.into(), text: text.into() }
    }
}

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct AgentLiveView {
    id: ElementId,
    agent_name: SharedString,
    task: SharedString,
    state: AgentState,
    frame: Option<AnyElement>,
    log: Vec<LogEntry>,
    progress: f32,
    animated: bool,
    on_pause: Option<Handler>,
    on_stop: Option<Handler>,
    on_take_over: Option<Handler>,
}

impl AgentLiveView {
    pub fn new(id: impl Into<ElementId>) -> Self {
        AgentLiveView {
            id: id.into(),
            agent_name: SharedString::default(),
            task: SharedString::default(),
            state: AgentState::Acting,
            frame: None,
            log: Vec::new(),
            progress: 0.,
            animated: true,
            on_pause: None,
            on_stop: None,
            on_take_over: None,
        }
    }

    pub fn agent_name(mut self, name: impl Into<SharedString>) -> Self {
        self.agent_name = name.into();
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = task.into();
        self
    }

    pub fn state(mut self, state: AgentState) -> Self {
        self.state = state;
        self
    }

    /// What the agent is looking at. Default: a mock browser window ([`MockBrowser`]).
    pub fn frame(mut self, frame: impl IntoElement) -> Self {
        self.frame = Some(frame.into_any_element());
        self
    }

    pub fn log(mut self, log: impl IntoIterator<Item = LogEntry>) -> Self {
        self.log = log.into_iter().collect();
        self
    }

    /// 0 to 100.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress.clamp(0., 100.);
        self
    }

    /// Default true; off holds every animation at its resting frame (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn on_pause(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    pub fn on_stop(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(handler));
        self
    }

    pub fn on_take_over(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_take_over = Some(Rc::new(handler));
        self
    }
}

/// Web `WORKING`: Pause and Stop apply.
fn working(state: AgentState) -> bool {
    matches!(state, AgentState::Thinking | AgentState::Acting | AgentState::Waiting)
}

/// Web `hz-live`: opacity 1 → .5 → 1 and scale 1 → .8 → 1 over 2 s.
struct LiveDotView;

impl Render for LiveDotView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let ai = theme.color.ai_2;
        div().size_full().flex().items_center().justify_center().child(
            div().rounded_full().bg(ai).shadow(live_dot_shadow(theme)).size(sp(7.)).with_animation(
                "hz-live",
                Animation::new(Duration::from_secs(2)).repeat(),
                |dot, t| {
                    let k = 1. - (1. - (2. * std::f32::consts::PI * t).cos()) / 2.;
                    dot.opacity(0.5 + 0.5 * k).size(px(7. * (0.8 + 0.2 * k)))
                },
            ),
        )
    }
}

fn live_dot_shadow(theme: &Theme) -> Vec<gpui::BoxShadow> {
    let ai = theme.color.ai_2;
    vec![
        gpui::BoxShadow {
            color: ai.opacity(0.6),
            offset: gpui::point(px(0.), px(0.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        },
        ring(2., ai.opacity(0.25)),
    ]
}

fn live_badge(id: &ElementId, animated: bool, window: &mut Window, cx: &mut App) -> AnyElement {
    let dot = if animated {
        let style = StyleRefinement::default().size(sp(7.)).flex_none();
        motion::isolated((id.clone(), "live-dot"), style, window, cx, |_| LiveDotView, |_| false)
    } else {
        let theme = cx.theme();
        div().size(sp(7.)).flex_none().rounded_full().bg(theme.color.ai_2).shadow(live_dot_shadow(theme)).into_any_element()
    };
    let theme = cx.theme();
    let tone = Tone::Ai.colors(theme);
    let xs = theme.text.xs;
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sp(4.))
        .h(sp(22.))
        .px(sp(10.))
        .rounded_full()
        .bg(tone.tint)
        .text_color(tone.tint_fg)
        .text_size(px(xs.size))
        .line_height(px(xs.line_height))
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(dot)
        .child(web_text("LIVE"))
        .into_any_element()
}

/// The mock cursor's path (web `hz-cursor-path`, 8 s `--hz-ease-in-out`): (left %, top %) keyframes.
const CURSOR_PATH: [(f32, f32); 5] = [(0.18, 0.28), (0.64, 0.24), (0.72, 0.62), (0.30, 0.70), (0.18, 0.28)];

fn cursor_at(t: f32) -> (f32, f32) {
    let seg = (t * 4.).min(3.9999);
    let i = seg.floor() as usize;
    let f = seg - i as f32;
    // `--hz-ease-in-out` approximated by smoothstep within each segment.
    let e = f * f * (3. - 2. * f);
    let (a, b) = (CURSOR_PATH[i], CURSOR_PATH[i + 1]);
    (a.0 + (b.0 - a.0) * e, a.1 + (b.1 - a.1) * e)
}

struct CursorView;

impl Render for CursorView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let dot = cursor_dot(true, theme);
        div().size_full().child(dot.with_animation("hz-cursor", Animation::new(Duration::from_secs(8)).repeat(), |dot, t| {
            let (x, y) = cursor_at(t);
            dot.left(relative(x)).top(relative(y))
        }))
    }
}

/// The 14 px cursor dot, centred on its `left`/`top` point (web `-translate-x-1/2 -translate-y-1/2`).
fn cursor_dot(active: bool, theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let mut shadows = vec![ring(2., c.surface)];
    if active {
        shadows.splice(0..0, ai_glow(theme));
    }
    div()
        .absolute()
        .size(sp(14.))
        // web: -translate-x-1/2 — centres the 14px dot on its anchor point
        .ml(sp(-7.))
        // web: -translate-y-1/2 — centres the 14px dot on its anchor point
        .mt(sp(-7.))
        .rounded_full()
        .bg(if active { c.ai_2 } else { c.fg_subtle })
        .shadow(shadows)
}

/// A neutral stand-in for the page the agent drives (web `MockBrowser` and the stories' `Frame`): title bar with
/// traffic dots and an address pill, placeholder skeletons and, when `cursor` is set, the agent's cursor (moving
/// while `active` and animated).
#[derive(IntoElement)]
pub struct MockBrowser {
    id: ElementId,
    url: SharedString,
    cursor: bool,
    active: bool,
    animated: bool,
}

impl MockBrowser {
    pub fn new(id: impl Into<ElementId>, url: impl Into<SharedString>) -> Self {
        MockBrowser { id: id.into(), url: url.into(), cursor: false, active: false, animated: true }
    }

    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl RenderOnce for MockBrowser {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let MockBrowser { id, url, cursor, active, animated } = self;
        let animated = animated && !motion::reduced(cx);
        let moving = cursor && active && animated;
        let cursor_el = if moving {
            let style = StyleRefinement::default().absolute().inset_0();
            Some(motion::isolated((id.clone(), "cursor"), style, window, cx, |_| CursorView, |_| false))
        } else if cursor {
            let (x, y) = CURSOR_PATH[0];
            Some(cursor_dot(active, cx.theme()).left(relative(x)).top(relative(y)).into_any_element())
        } else {
            None
        };
        let theme = cx.theme();
        let c = &theme.color;
        let radius = theme.radius.card;
        let skeleton = |key: &str| Skeleton::new((id.clone(), SharedString::from(key.to_string()))).animated(animated);
        div()
            .flex()
            .flex_col()
            .h_full()
            .min_h(sp(240.))
            .rounded(px(radius))
            .bg(c.surface)
            .shadow(elevation_with_ring(theme, 2, c.line))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(sp(32.))
                    .items_center()
                    .gap(sp(8.))
                    .px(sp(12.))
                    .rounded_t(px(radius))
                    .bg(c.hover_2)
                    .shadow(vec![hairline(Edge::Bottom, c.line)])
                    .child(div().flex().gap(sp(6.)).children((0..3).map(|_| div().size(sp(10.)).rounded_full().bg(c.line_strong))))
                    .child(
                        div()
                            .mx_auto()
                            .flex()
                            .h(sp(20.))
                            .w(relative(0.6))
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(c.well)
                            .shadow(theme.depth.well.box_shadows())
                            .px(sp(12.))
                            .font_family(theme.font.mono.clone())
                            .text_size(px(theme.text.xs.size))
                            .line_height(px(theme.text.xs.line_height))
                            .text_color(c.fg_subtle)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(web_text(url)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(sp(12.))
                    .p(sp(16.))
                    .child(skeleton("title").width(px(150.)).height(14.))
                    .child(div().flex().gap(sp(12.)).children(["a", "b", "c"].map(|k| {
                        div().flex_1().min_w_0().child(skeleton(k).height(58.).radius(SkeletonRadius::Card))
                    })))
                    .child(skeleton("lines").lines(4))
                    .children(cursor_el),
            )
    }
}

impl RenderOnce for AgentLiveView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let AgentLiveView { id, agent_name, task, state, frame, log, progress, animated, on_pause, on_stop, on_take_over } =
            self;
        let animated = animated && !motion::reduced(cx);
        let live = state.is_live();
        let work = working(state);

        // The log follows its newest entry: scroll to the end whenever the entry count changes.
        let scroll = window.use_keyed_state((id.clone(), "log-scroll"), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let seen = window.use_keyed_state((id.clone(), "log-len"), cx, |_, _| usize::MAX);
        if *seen.read(cx) != log.len() {
            seen.update(cx, |n, _| *n = log.len());
            let scroll = scroll.clone();
            window.on_next_frame(move |_, _| scroll.scroll_to_bottom());
        }

        let badge = live.then(|| live_badge(&id, animated, window, cx));
        let frame = frame.unwrap_or_else(|| {
            MockBrowser::new((id.clone(), "browser"), "billing.example.test/plans")
                .cursor(true)
                .active(live)
                .animated(animated)
                .into_any_element()
        });
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let radius = theme.radius.window;
        let newest = log.len().saturating_sub(1);
        let entries = log.iter().enumerate().map(|(i, e)| {
            div()
                .flex()
                .flex_col()
                .gap(sp(2.))
                .text_size(px(t.sm.size))
                .line_height(px(t.sm.line_height))
                .text_color(if i == newest { c.fg } else { c.fg_muted })
                .child(
                    div()
                        .font_family(theme.font.mono.clone())
                        .text_size(px(t.xs.size))
                        .line_height(px(t.xs.line_height))
                        .text_color(c.fg_subtle)
                        .font_features(tabular())
                        .child(web_text(e.time.clone())),
                )
                .child(web_text(e.text.clone()))
        });
        let button = |key: &'static str, label: &'static str| Button::new((id.clone(), key), label).size(Size::Sm);
        let pause = button("pause", "Pause")
            .leading(IconName::Pause)
            .disabled(!work)
            .when_some(on_pause, |b, h| b.on_click(move |e, w, cx| h(e, w, cx)));
        let take_over = button("take-over", "Take over")
            .leading(IconName::User)
            .disabled(state == AgentState::Done)
            .when_some(on_take_over, |b, h| b.on_click(move |e, w, cx| h(e, w, cx)));
        let stop = button("stop", "Stop")
            .leading_element(Icon::new(IconName::Stop).size(sp(14.)).color(c.danger))
            .disabled(!work)
            .when_some(on_stop, |b, h| b.on_click(move |e, w, cx| h(e, w, cx)));

        let shadows = if live {
            theme.depth.elevation[3].box_shadows()
        } else {
            elevation_with_ring(theme, 3, c.line)
        };
        div()
            .id(id.clone())
            .relative()
            .flex()
            .flex_col()
            .rounded(px(radius))
            .bg(c.surface)
            .shadow(shadows)
            .font_family(theme.font.sans.clone())
            .when(live, |this| this.children(ai_ring_layers(radius, c.surface, theme)))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(sp(12.))
                    .px(sp(16.))
                    .py(sp(12.))
                    .child(
                        AgentStatus::new((id.clone(), "status"), state)
                            .name(agent_name)
                            .detail(task)
                            .animated(animated)
                            .min_w_0()
                            .flex_1(),
                    )
                    .children(badge),
            )
            .child(
                ProgressBar::new((id.clone(), "progress"))
                    .size(ProgressSize::Xs)
                    .tone(if live { ProgressTone::Ai } else { ProgressTone::Ink })
                    .value(progress)
                    .show_value(false)
                    .animated(animated),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .min_h_0()
                    .flex_1()
                    .child(div().min_w_0().flex_1().bg(c.well).p(sp(12.)).child(frame))
                    .child(
                        div()
                            .w(sp(240.))
                            .flex_none()
                            .flex()
                            .flex_col()
                            .min_h_0()
                            .shadow(vec![hairline(Edge::Left, c.line)])
                            .child(
                                div()
                                    .px(sp(12.))
                                    .pb(sp(6.))
                                    .pt(sp(12.))
                                    .child(Text::new("Action log").size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle)),
                            )
                            .child(
                                div()
                                    .id((id.clone(), "log"))
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .max_h(sp(256.))
                                    .gap(sp(8.))
                                    .px(sp(12.))
                                    .pb(sp(12.))
                                    .overflow_y_scroll()
                                    .track_scroll(&scroll)
                                    .children(entries),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(sp(8.))
                    .px(sp(16.))
                    .py(sp(12.))
                    .shadow(vec![hairline(Edge::Top, c.line)])
                    .child(pause)
                    .child(take_over)
                    .child(stop)
                    .child(
                        div()
                            .ml_auto()
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .text_color(c.fg_muted)
                            .font_features(tabular())
                            .child(web_text(format!("{}%", progress.round() as i32))),
                    ),
            )
    }
}
