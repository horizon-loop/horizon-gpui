//! Web preview stories `Sheet/*` (`horizon-ui/.design-sync/previews/Sheet.tsx`): modal, shot in a
//! 1280 x 900 window (see `mod.rs`).

use super::{VIEWPORT, behind, settled, stage};
use crate::registry::{Story, element_fn};
use gpui::{IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_overlays::prelude::*;

fn buttons(sheet: &DialogHandle, buttons: &[(&'static str, &'static str, ButtonVariant)]) -> impl IntoElement + use<> {
    div().flex().gap(px(8.)).children(buttons.iter().map(|&(id, label, variant)| {
        let sheet = sheet.clone();
        Button::new(id, label).variant(variant).on_click(move |_, window, cx| sheet.close(window, cx))
    }))
}

/// The zero-prop web demo: "Settings" with two fields, Cancel / Save.
#[cfg(feature = "fields")]
fn settings(side: SheetSide, width: f32, window: &mut gpui::Window, cx: &mut gpui::App) -> crate::registry::ElementFn {
    use gpui::{AppContext, Focusable};
    use horizon_fields::prelude::*;
    settled(cx);
    let name = cx.new(|cx| TextField::new("workspace", window, cx).default_value("kotlin-service"));
    let branch = cx.new(|cx| TextField::new("branch", window, cx).default_value("main"));
    let focus = name.read(cx).focus_handle(cx);
    element_fn(move |_, cx| {
        let (name, branch) = (name.clone(), branch.clone());
        stage(600., cx).child(behind("Workspace content behind the sheet", cx)).child(
            Sheet::new("settings")
                .default_open(true)
                .side(side)
                .width(width)
                .title("Settings")
                .description("Changes apply to this workspace.")
                .initial_focus(&focus)
                .body(move |_, _, _| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(16.))
                        .child(FormField::new().label("Workspace name").child(name.clone()))
                        .child(FormField::new().label("Default branch").child(branch.clone()))
                })
                .footer(|sheet, _, _| {
                    buttons(sheet, &[("cancel", "Cancel", ButtonVariant::Ghost), ("save", "Save", ButtonVariant::Primary)])
                }),
        )
    })
}

#[cfg(feature = "fields")]
pub const RIGHT: Story = Story {
    component: "Sheet",
    story: "Right",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| settings(SheetSide::Right, 420., window, cx),
};

#[cfg(feature = "fields")]
pub const LEFT: Story = Story {
    component: "Sheet",
    story: "Left",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| settings(SheetSide::Left, 320., window, cx),
};

#[cfg(feature = "fields")]
pub const BOTTOM: Story = Story {
    component: "Sheet",
    story: "Bottom",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| {
        use gpui::{AppContext, Focusable};
        use horizon_fields::prelude::*;
        settled(cx);
        let branch = cx.new(|cx| TextField::new("branch", window, cx).default_value("rate-table-refactor"));
        let agent = cx.new(|cx| TextField::new("agent", window, cx).default_value("Apollo Balanced"));
        let focus = branch.read(cx).focus_handle(cx);
        element_fn(move |_, cx| {
            let (branch, agent) = (branch.clone(), agent.clone());
            stage(600., cx).child(behind("Workspace content behind the sheet", cx)).child(
                Sheet::new("run-details")
                    .default_open(true)
                    .side(SheetSide::Bottom)
                    .title("Run details")
                    .description("billing-service · rate-table-refactor")
                    .initial_focus(&focus)
                    .body(move |_, _, _| {
                        div()
                            .flex()
                            .gap(px(16.))
                            .child(FormField::new().label("Branch").child(branch.clone()))
                            .child(FormField::new().label("Agent").child(agent.clone()))
                    })
                    .footer(|sheet, _, _| {
                        buttons(sheet, &[("close", "Close", ButtonVariant::Ghost), ("rerun", "Rerun", ButtonVariant::Primary)])
                    }),
            )
        })
    },
};

#[cfg(feature = "choice")]
pub const CUSTOM_CONTENT: Story = Story {
    component: "Sheet",
    story: "CustomContent",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |_, cx| {
        use horizon_choice::prelude::*;
        settled(cx);
        element_fn(|_, cx| {
            stage(600., cx).child(behind("Workspace content behind the sheet", cx)).child(
                Sheet::new("notifications")
                    .default_open(true)
                    .width(380.)
                    .title("Notifications")
                    .description("Choose what Apollo tells you about.")
                    .body(|_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(Switch::new("finished").checked(true).label("Run finished"))
                            .child(Switch::new("failed").checked(true).label("Checks failed"))
                            .child(Switch::new("review").label("Review requested"))
                    })
                    .footer(|sheet, _, _| buttons(sheet, &[("done", "Done", ButtonVariant::Primary)])),
            )
        })
    },
};

#[cfg(feature = "fields")]
pub const DARK_THEME: Story = Story {
    component: "Sheet",
    story: "DarkTheme",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| settings(SheetSide::Right, 420., window, cx),
};
