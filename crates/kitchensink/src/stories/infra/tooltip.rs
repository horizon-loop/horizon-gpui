//! Web preview stories `Tooltip/*` (`horizon-ui/.design-sync/previews/Tooltip.tsx`). The web stage
//! shrink-wraps its trigger and the bubble overflows it, so the stories are shot as `@<width>` blocks: run
//! `fidelity/run.sh <slot> Tooltip/Default@240,Tooltip/WithShortcutBelow@240,Tooltip/TextOnlyRight@640,Tooltip/DarkTheme@240`.

use crate::registry::{Story, element_fn};
use gpui::{App, Div, IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// Web: `padding: 24; min-height: 260; display: flex; align-items: center; justify-content: center;
/// background: canvas`.
fn stage(cx: &App) -> Div {
    div().flex().items_center().justify_center().p(px(24.)).min_h(px(260.)).size_full().bg(cx.theme().color.canvas)
}

/// The zero-prop web demo: "Run tests ⌘R" over a ghost Play icon button.
fn run_tests() -> impl IntoElement {
    Tooltip::new("run-tests-tip", "Run tests")
        .shortcut(["⌘", "R"])
        .open(true)
        .child(IconButton::new("run-tests", IconName::Play).label("Run tests"))
}

pub const DEFAULT: Story = Story {
    component: "Tooltip",
    story: "Default",
    width: 240.,
    height: 260.,
    build: |_, _| element_fn(|_, cx| stage(cx).child(run_tests())),
};

pub const WITH_SHORTCUT_BELOW: Story = Story {
    component: "Tooltip",
    story: "WithShortcutBelow",
    width: 240.,
    height: 260.,
    build: |_, _| {
        element_fn(|_, cx| {
            stage(cx).child(
                Tooltip::new("ask-tip", "Ask Apollo")
                    .side(Side::Bottom)
                    .shortcut(["⌘", "I"])
                    .open(true)
                    .child(IconButton::new("ask", IconName::Sparkles).label("Ask Apollo").variant(ButtonVariant::Ghost)),
            )
        })
    },
};

pub const TEXT_ONLY_RIGHT: Story = Story {
    component: "Tooltip",
    story: "TextOnlyRight",
    width: 640.,
    height: 260.,
    build: |_, _| {
        element_fn(|_, cx| {
            stage(cx).child(
                Tooltip::new("deploy-tip", "Deploys billing-service to staging")
                    .side(Side::Right)
                    .open(true)
                    .child(Button::new("deploy", "Deploy").variant(ButtonVariant::Secondary).leading(IconName::Rocket)),
            )
        })
    },
};

/// The web story wraps the demo in `HorizonProvider theme="dark"`: shoot it with `--theme dark`.
pub const DARK_THEME: Story = Story {
    component: "Tooltip",
    story: "DarkTheme",
    width: 240.,
    height: 260.,
    build: |_, _| element_fn(|_, cx| stage(cx).child(run_tests())),
};
