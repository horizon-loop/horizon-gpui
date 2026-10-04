//! Web preview stories `Checkbox/*` (`horizon-ui/.design-sync/previews/Checkbox.tsx`). The web
//! stories are uncontrolled (`defaultChecked`); here each box just renders that state.

use crate::registry::{Story, element_fn};
use gpui::{Div, FontWeight, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 12; padding: 16; width: 320`.
fn col() -> Div {
    div().flex().flex_col().gap(px(12.)).p(px(16.)).w(px(320.))
}

fn checkbox(id: &'static str, label: &'static str, checked: CheckedState) -> Checkbox {
    Checkbox::new(id).label(label).checked(checked)
}

pub const DEFAULT: Story = Story {
    component: "Checkbox",
    story: "Default",
    width: 320.,
    height: 134.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(checkbox("optimize", "Optimize imports on the fly", CheckedState::Unchecked))
                .child(
                    checkbox("format", "Format on save", CheckedState::Checked)
                        .description("Runs the formatter before every commit"),
                )
                .child(checkbox("select-all", "Select all modules", CheckedState::Indeterminate))
        })
    },
};

pub const STATES: Story = Story {
    component: "Checkbox",
    story: "States",
    width: 320.,
    height: 180.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(checkbox("hover", "Hover", CheckedState::Unchecked).state(ControlState::Hover))
                .child(checkbox("focused", "Focused", CheckedState::Checked).state(ControlState::Focused))
                .child(checkbox("pressed", "Pressed", CheckedState::Unchecked).state(ControlState::Pressed))
                .child(checkbox("disabled", "Disabled", CheckedState::Unchecked).disabled(true))
                .child(checkbox("disabled-checked", "Disabled checked", CheckedState::Checked).disabled(true))
        })
    },
};

pub const SETTINGS_GROUP: Story = Story {
    component: "Checkbox",
    story: "SettingsGroup",
    width: 320.,
    height: 194.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let heading = div()
                .text_size(px(theme.text.sm.size))
                .line_height(px(theme.text.sm.line_height))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.color.fg)
                .child("Before commit");
            col()
                .child(heading)
                .child(checkbox("reformat", "Reformat code", CheckedState::Checked))
                .child(checkbox("unit-tests", "Run unit tests in billing-service", CheckedState::Checked))
                .child(checkbox("todo", "Check TODO comments", CheckedState::Unchecked))
                .child(
                    checkbox("commit-message", "Generate commit message", CheckedState::Unchecked)
                        .description("Apollo summarizes the staged diff"),
                )
        })
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const DARK_THEME: Story = Story {
    component: "Checkbox",
    story: "DarkTheme",
    width: 320.,
    height: 166.,
    build: |_, _| {
        element_fn(|_, cx| {
            col()
                .bg(cx.theme().color.canvas)
                .child(checkbox("optimize", "Optimize imports on the fly", CheckedState::Unchecked))
                .child(
                    checkbox("format", "Format on save", CheckedState::Checked)
                        .description("Runs the formatter before every commit"),
                )
                .child(checkbox("select-all", "Select all modules", CheckedState::Indeterminate))
                .child(checkbox("disabled-checked", "Disabled checked", CheckedState::Checked).disabled(true))
        })
    },
};
