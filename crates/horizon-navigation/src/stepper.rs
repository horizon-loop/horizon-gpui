//! `Stepper` (web `overlays/Stepper.tsx`, node looks from `feedback/ProgressSteps.tsx`; GPUIX
//! `overlays/Stepper.tsx`): a numbered wizard. Done steps show a check, the current step wears the accent ring,
//! connectors fill as you advance.
//!
//! Nodes: 24px circles, `text-hz-xs font-medium tabular`; done `bg-success text-on-fill` with a 14px check, active
//! `bg-surface text-accent ring-2 ring-accent`, pending `bg-surface text-fg-subtle ring-1 ring-line-strong` (rings
//! are spread shadows: no layout, as CSS). Connectors: `mx-2 h-0.5 flex-1 rounded-full bg-line-strong`, the success
//! fill growing over 260 ms `--hz-ease-out` when its step is done. Labels `mt-2 pr-2 text-hz-sm` (done `fg`, active
//! `font-medium fg`, pending `fg-muted`) with `text-hz-xs fg-subtle` descriptions. The body is a `rounded-hz-card
//! bg-hz-hover-2 p-4` panel that slides up (`hz-animate-slide-up`: 6px + fade, `dur-3`) when the step changes, then
//! Back (ghost) and Next / Finish (primary).
//!
//! Done and current nodes are buttons (go back to that step); later nodes are inert. Current step: controlled
//! (`current` + `on_current_change`) or uncontrolled (`default_current`). Motion only on a change (not on mount), in
//! the owning view, frames only while it runs; reduced motion jumps.

use horizon_core::sp;
use crate::motion::{Transition, animate, ease_out};
use crate::text::tabular;
use gpui::{
    Animation, AnimationExt, AnyElement, App, BoxShadow, ElementId, FontWeight, Hsla, IntoElement, ParentElement,
    Refineable, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, point, prelude::*, px, relative,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{Button, ButtonVariant, Icon, IconName};
use horizon_core::{ActiveTheme, interaction};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// One wizard step.
#[derive(Clone)]
pub struct StepperStep {
    id: SharedString,
    label: SharedString,
    description: Option<SharedString>,
}

impl StepperStep {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        StepperStep { id: id.into(), label: label.into(), description: None }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Done,
    Active,
    Pending,
}

type IndexHandler = Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;
type FinishHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    steps: Vec<StepperStep>,
    current: Option<usize>,
    default_current: usize,
    on_current_change: Option<IndexHandler>,
    on_finish: Option<FinishHandler>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Stepper {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Stepper {
            id: id.into(),
            steps: Vec::new(),
            current: None,
            default_current: 0,
            on_current_change: None,
            on_finish: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = StepperStep>) -> Self {
        self.steps.extend(steps);
        self
    }

    /// Controlled current step index; pair with [`Stepper::on_current_change`].
    pub fn current(mut self, index: usize) -> Self {
        self.current = Some(index);
        self
    }

    pub fn default_current(mut self, index: usize) -> Self {
        self.default_current = index;
        self
    }

    pub fn on_current_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_current_change = Some(Rc::new(handler));
        self
    }

    /// Called when Finish is pressed on the last step.
    pub fn on_finish(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_finish = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Stepper {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Stepper {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct StepperState {
    index: usize,
    /// The index last rendered, and whether it ever changed (the body slides only after a change).
    shown: usize,
    changed: bool,
    connectors: Vec<Transition>,
}

/// A ring outside the box (`ring-N`): a spread shadow, no layout.
fn ring(width: f32, color: Hsla) -> BoxShadow {
    BoxShadow { color, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(width), inset: false }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Stepper { id, steps, current, default_current, on_current_change, on_finish, children, style } = self;
        let last = steps.len().saturating_sub(1);
        let state = window.use_keyed_state((id.clone(), "stepper"), cx, move |_, _| StepperState {
            index: default_current,
            shown: default_current.min(last),
            changed: false,
            connectors: Vec::new(),
        });
        let controlled = current.is_some();
        let index = current.unwrap_or(state.read(cx).index).min(last);
        let animate = animate(cx);
        let d3 = cx.theme().duration.d3;
        let now = Instant::now();
        let (fills, slide) = state.update(cx, |s, _| {
            if s.shown != index {
                s.shown = index;
                s.changed = true;
            }
            s.connectors.resize_with(last, || Transition::settled(0.));
            let fills: Vec<f32> = s
                .connectors
                .iter_mut()
                .enumerate()
                .map(|(i, t)| {
                    let target = if i < index { 1. } else { 0. };
                    // First render: settled at the target.
                    if !s.changed && !t.running() {
                        *t = Transition::settled(target);
                    }
                    t.set(target, d3, animate, now);
                    t.progress(window, now)
                })
                .collect();
            (fills, s.changed && animate)
        });

        let set: Rc<dyn Fn(usize, &mut Window, &mut App)> = Rc::new({
            let state = state.clone();
            move |to, window, cx| {
                if to == index {
                    return;
                }
                if !controlled {
                    state.update(cx, |s, cx| {
                        s.index = to;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_current_change {
                    handler(&to, window, cx);
                }
            }
        });
        let foci: Vec<Option<interaction::Focus>> = (0..steps.len())
            .map(|i| (i <= index).then(|| interaction::focus(&node_id(&id, &steps[i].id), window, cx)))
            .collect();

        let theme = cx.theme();
        let c = theme.color;
        let (xs, sm, md) = (theme.text.xs, theme.text.sm, theme.text.md);
        let card_radius = theme.radius.card;

        let nodes = steps.iter().zip(foci).enumerate().map(|(i, (step, focus))| {
            let status = if i < index { Status::Done } else if i == index { Status::Active } else { Status::Pending };
            let node = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(24.))
                .rounded_full()
                .text_size(px(xs.size))
                .line_height(px(xs.line_height))
                .font_weight(FontWeight::MEDIUM)
                .font_features(tabular())
                .map(|this| match status {
                    Status::Done => this.bg(c.success).text_color(c.on_fill).child(Icon::new(IconName::Check).size(sp(14.))),
                    Status::Active => this
                        .bg(c.surface)
                        .text_color(c.accent)
                        .shadow(vec![ring(2., c.accent)])
                        .child(web_text(SharedString::from((i + 1).to_string()))),
                    Status::Pending => this
                        .bg(c.surface)
                        .text_color(c.fg_subtle)
                        .shadow(vec![ring(1., c.line_strong)])
                        .child(web_text(SharedString::from((i + 1).to_string()))),
                });
            let button = div().id(node_id(&id, &step.id)).relative().flex().flex_none().rounded_full().child(node);
            let button = match focus {
                Some(focus) => {
                    let set = set.clone();
                    button
                        .cursor_pointer()
                        .track_focus(&focus.handle)
                        .on_click(move |_, window, cx| set(i, window, cx))
                        .when(focus.visible, |this| this.child(interaction::focus_ring(12., c.focus_ring)))
                }
                None => button,
            };
            let connector = (i < last).then(|| {
                div()
                    .flex_1()
                    .mx(sp(8.))
                    .h(px(2.))
                    .rounded_full()
                    .bg(c.line_strong)
                    .overflow_hidden()
                    .child(div().h_full().w(relative(fills[i])).rounded_full().bg(c.success))
            });
            let label_color_weight = match status {
                Status::Done => (c.fg, FontWeight::NORMAL),
                Status::Active => (c.fg, FontWeight::MEDIUM),
                Status::Pending => (c.fg_muted, FontWeight::NORMAL),
            };
            let labels = div()
                .mt(sp(8.))
                .min_w_0()
                .pr(sp(8.))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .child(
                    div()
                        .text_color(label_color_weight.0)
                        .font_weight(label_color_weight.1)
                        .child(web_text(step.label.clone())),
                )
                .children(step.description.clone().map(|d| {
                    div().text_size(px(xs.size)).line_height(px(xs.line_height)).text_color(c.fg_subtle).child(web_text(d))
                }));
            div()
                .flex()
                .flex_col()
                .when(i == last, |this| this.flex_none())
                .when(i != last, |this| this.flex_1().min_w_0())
                .child(div().flex().items_center().child(button).children(connector))
                .child(labels)
        });

        let body: Vec<AnyElement> = if children.is_empty() {
            let text = steps
                .get(index)
                .and_then(|s| s.description.clone())
                .unwrap_or_else(|| format!("Step {} of {}", index + 1, steps.len()).into());
            vec![
                div()
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .text_color(c.fg_muted)
                    .child(web_text(text))
                    .into_any_element(),
            ]
        } else {
            children
        };
        let panel = div().relative().rounded(px(card_radius)).bg(c.hover_2).p(sp(16.)).children(body);
        let panel = if slide {
            panel
                .with_animation(
                    (id.clone(), SharedString::from(format!("slide-{index}"))),
                    Animation::new(Duration::from_secs_f32(d3)).with_easing(ease_out),
                    |panel, t| panel.opacity(t).top(px(6. * (1. - t))),
                )
                .into_any_element()
        } else {
            panel.into_any_element()
        };

        let back = Button::new((id.clone(), "back"), "Back").variant(ButtonVariant::Ghost).disabled(index == 0).on_click({
            let set = set.clone();
            move |_, window, cx| set(index.saturating_sub(1), window, cx)
        });
        let forward = if index < last {
            let set = set.clone();
            Button::new((id.clone(), "next"), "Next").variant(ButtonVariant::Primary).on_click(move |_, window, cx| set(index + 1, window, cx))
        } else {
            Button::new((id.clone(), "finish"), "Finish").variant(ButtonVariant::Primary).on_click(move |_, window, cx| {
                if let Some(handler) = &on_finish {
                    handler(window, cx);
                }
            })
        };

        let mut root = div().flex().flex_col().gap(sp(20.));
        root.style().refine(&style);
        root.child(div().flex().items_start().children(nodes))
            .child(panel)
            .child(div().flex().items_center().justify_between().child(back).child(forward))
    }
}

fn node_id(id: &ElementId, step: &SharedString) -> ElementId {
    (id.clone(), SharedString::from(format!("step-{step}"))).into()
}
