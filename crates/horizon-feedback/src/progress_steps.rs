//! `ProgressSteps`: ordered build/task steps joined by connectors (web `feedback/ProgressSteps.tsx`). The active
//! step's node shows the core [`Spinner`] (its own isolated animated view); a connector's success fill grows over
//! 260 ms once its step is done.

use horizon_core::sp;
use crate::alert::ring;
use crate::tween;
use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder, px, relative, svg,
};
use horizon_core::components::spinner::SPINNER_SVG;
use horizon_core::components::text::web_text;
use horizon_core::prelude::{Icon, IconName, Spinner, SpinnerTone};
use horizon_core::{ActiveTheme, Theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepStatus {
    Done,
    Active,
    Pending,
    Error,
}

/// One step: a stable `id` (keys the spinner and connector state), a label and an optional description.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressStep {
    pub id: SharedString,
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub status: StepStatus,
}

impl ProgressStep {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, status: StepStatus) -> Self {
        ProgressStep { id: id.into(), label: label.into(), description: None, status }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepsOrientation {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(IntoElement)]
pub struct ProgressSteps {
    id: ElementId,
    steps: Vec<ProgressStep>,
    orientation: StepsOrientation,
    animated: bool,
    style: StyleRefinement,
}

impl ProgressSteps {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = ProgressStep>) -> Self {
        ProgressSteps {
            id: id.into(),
            steps: steps.into_iter().collect(),
            orientation: StepsOrientation::Horizontal,
            animated: true,
            style: StyleRefinement::default(),
        }
    }

    pub fn orientation(mut self, orientation: StepsOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Default on. Off shows the active step's spinner at rest (no frames).
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }
}

impl Styled for ProgressSteps {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Web `STEP_NODE`: a 24px disc (done: success + check; error: danger + cross; active: surface with a 2px accent ring
/// and the spinner; pending: surface, 1px `line-strong` ring, the step number).
fn node(step: &ProgressStep, index: usize, spinner: Option<AnyElement>, theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let xs = theme.text.xs;
    let base = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sp(24.))
        .rounded_full()
        .text_size(px(xs.size))
        .line_height(px(xs.line_height))
        .font_weight(FontWeight::MEDIUM);
    match step.status {
        StepStatus::Done => base.bg(c.success).child(Icon::new(IconName::Check).size(sp(14.)).color(c.on_fill)),
        StepStatus::Error => base.bg(c.danger).child(Icon::new(IconName::Close).size(sp(14.)).color(c.on_fill)),
        StepStatus::Active => base.bg(c.surface).shadow(vec![ring(c.accent, 2.)]).children(spinner),
        StepStatus::Pending => base
            .bg(c.surface)
            .text_color(c.fg_subtle)
            .shadow(vec![ring(c.line_strong, 1.)])
            .child(web_text(SharedString::from((index + 1).to_string()))),
    }
}

/// Web `StepConnector`: a `line-strong` track with a success fill that grows when `filled`.
fn connector(fill: f32, vertical: bool, theme: &Theme) -> gpui::Div {
    let c = &theme.color;
    let track = div().flex_1().overflow_hidden().rounded_full().bg(c.line_strong);
    let bar = div().rounded_full().bg(c.success);
    if vertical {
        track.mt(sp(4.)).min_h(sp(16.)).w(px(2.)).child(bar.w_full().h(relative(fill)))
    } else {
        track.mx(sp(8.)).h(px(2.)).child(bar.h_full().w(relative(fill)))
    }
}

impl RenderOnce for ProgressSteps {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let vertical = self.orientation == StepsOrientation::Vertical;
        let count = self.steps.len();
        // Per step: the spinner (active only) and the connector fill (all but the last), resolved before the theme
        // borrow.
        let parts: Vec<(Option<AnyElement>, f32)> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| {
                let spinner = (step.status == StepStatus::Active).then(|| {
                    if self.animated {
                        Spinner::new((self.id.clone(), step.id.clone()))
                            .size(14.)
                            .tone(SpinnerTone::Accent)
                            .into_any_element()
                    } else {
                        svg()
                            .path(SPINNER_SVG)
                            .size(sp(14.))
                            .flex_none()
                            .text_color(cx.theme().color.accent)
                            .into_any_element()
                    }
                });
                let target = if step.status == StepStatus::Done { 1. } else { 0. };
                let fill = if i + 1 < count {
                    tween::value(
                        (ElementId::from((self.id.clone(), step.id.clone())), "hz-connector"),
                        target,
                        window,
                        cx,
                    )
                } else {
                    target
                };
                (spinner, fill)
            })
            .collect();

        // Horizontal: a CSS flex item never shrinks below its min-content (the longest word of its label), so labels
        // wrap between words. GPUI's text reports its whole line as min-content; measure the words instead.
        let (sm, xs) = (cx.theme().text.sm, cx.theme().text.xs);
        let min_widths: Vec<f32> = if vertical {
            Vec::new()
        } else {
            self.steps
                .iter()
                .map(|step| {
                    let weight = match step.status {
                        StepStatus::Active | StepStatus::Error => FontWeight::MEDIUM,
                        StepStatus::Done | StepStatus::Pending => FontWeight::NORMAL,
                    };
                    let label = longest_word(&step.label, sm.size, weight, window);
                    let description =
                        step.description.as_ref().map_or(0., |d| longest_word(d, xs.size, FontWeight::NORMAL, window));
                    // + the text's `pr-2`; at least the 24px node.
                    (label.max(description) + 8.).max(24.)
                })
                .collect()
        };

        let theme = cx.theme();
        let c = &theme.color;
        let mut root = div().flex().when(vertical, |d| d.flex_col()).when(!vertical, |d| d.items_start());
        root.style().refine(&self.style);
        root.children(self.steps.into_iter().zip(parts).enumerate().map(|(i, (step, (spinner, fill)))| {
            let last = i + 1 == count;
            let (label_color, label_weight) = match step.status {
                StepStatus::Done => (c.fg, FontWeight::NORMAL),
                StepStatus::Active => (c.fg, FontWeight::MEDIUM),
                StepStatus::Pending => (c.fg_muted, FontWeight::NORMAL),
                StepStatus::Error => (c.danger_fg, FontWeight::MEDIUM),
            };
            let node = node(&step, i, spinner, theme);
            let text = div()
                .min_w_0()
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .map(|d| if vertical { d.pb(sp(16.)) } else { d.mt(sp(8.)).pr(sp(8.)) })
                .child(div().text_color(label_color).font_weight(label_weight).child(web_text(step.label)))
                .when_some(step.description, |d, description| {
                    d.child(
                        div()
                            .text_size(px(xs.size))
                            .line_height(px(xs.line_height))
                            .text_color(c.fg_subtle)
                            .child(web_text(description)),
                    )
                });
            if vertical {
                div()
                    .flex()
                    .gap(sp(12.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(node)
                            .when(!last, |d| d.child(connector(fill, true, theme))),
                    )
                    .child(text)
            } else {
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(min_widths[i]))
                    .map(|d| if last { d.flex_none() } else { d.flex_1() })
                    .child(
                        div().flex().items_center().child(node).when(!last, |d| d.child(connector(fill, false, theme))),
                    )
                    .child(text)
            }
        }))
    }
}

/// Width of the widest whitespace-separated word of `text` at `size` / `weight` in the inherited family.
fn longest_word(text: &str, size: f32, weight: FontWeight, window: &mut Window) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    text.split_whitespace()
        .map(|word| {
            let run = style.to_run(word.len());
            let line = window.text_system().shape_line(SharedString::from(word.to_string()), px(size), &[run], None);
            f32::from(line.width)
        })
        .fold(0., f32::max)
}
