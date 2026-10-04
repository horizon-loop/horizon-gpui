//! Web preview stories `Stepper/*` (`horizon-ui/.design-sync/previews/Stepper.tsx`).
//!
//! `WithStepContent` puts a `FormField` around a `TextField` in the step body. FormField belongs to the fields
//! category, so the story draws a story-local stand-in with the web FormField classes (`flex-col gap-1.5`, label
//! `text-hz-sm font-medium text-hz-fg`) around the core TextField; only the Stepper is under test.

use crate::registry::{Story, element_fn};
use gpui::{AppContext, Div, FontWeight, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;
use super::fixtures;

/// Web `pad`: `padding: 16; width: 720`.
fn pad() -> Div {
    div().flex().flex_col().p(px(16.)).w(px(720.))
}


fn release() -> Vec<StepperStep> {
    vec![
        StepperStep::new("build", "Build"),
        StepperStep::new("test", "Test"),
        StepperStep::new("stage", "Staging"),
        StepperStep::new("prod", "Production"),
    ]
}

pub const DEFAULT: Story = Story {
    component: "Stepper",
    story: "Default",
    width: 720.,
    height: 216.,
    build: |_, _| element_fn(|_, _| pad().child(Stepper::new("wizard").steps(fixtures::default_steps()).default_current(1))),
};

pub const WITH_STEP_CONTENT: Story = Story {
    component: "Stepper",
    story: "WithStepContent",
    width: 720.,
    height: 252.,
    build: |window, cx| {
        let field =
            cx.new(|cx| TextField::new("repo-url", window, cx).default_value("git@code.internal:billing/billing-service.git"));
        element_fn(move |_, cx| {
            let theme = cx.theme();
            let sm = theme.text.sm;
            let form_field = div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(sm.size))
                        .line_height(px(sm.line_height))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.color.fg)
                        .child("Repository URL"),
                )
                .child(field.clone());
            pad().child(Stepper::new("wizard").steps(fixtures::default_steps()).default_current(0).child(form_field))
        })
    },
};

pub const LAST_STEP: Story = Story {
    component: "Stepper",
    story: "LastStep",
    width: 720.,
    height: 200.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().child(
                Stepper::new("release").steps(release()).default_current(3).child(
                    div()
                        .text_color(cx.theme().color.fg_muted)
                        .child("billing-service 2.14.0 passed staging. Promote to production?"),
                ),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Stepper",
    story: "DarkTheme",
    width: 720.,
    height: 216.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().bg(cx.theme().color.canvas).child(Stepper::new("wizard").steps(fixtures::default_steps()).default_current(1))
        })
    },
};
