//! Web preview stories `Switch/*` (`horizon-ui/.design-sync/previews/Switch.tsx`). The web stories
//! are uncontrolled (`defaultChecked`); here each switch renders that value.

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_choice::prelude::*;
use horizon_core::Size;
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 12; padding: 16; width: 300`.
fn col() -> Div {
    div().flex().flex_col().items_start().gap(px(12.)).p(px(16.)).w(px(300.))
}

fn switch(id: &'static str, label: &'static str, checked: bool) -> Switch {
    Switch::new(id).label(label).checked(checked)
}

pub const DEFAULT: Story = Story {
    component: "Switch",
    story: "Default",
    width: 300.,
    height: 84.,
    build: |_, _| {
        element_fn(|_, _| col().child(switch("auto-save", "Auto-save", false)).child(switch("power", "Power save mode", true)))
    },
};

pub const SIZES: Story = Story {
    component: "Switch",
    story: "Sizes",
    width: 300.,
    height: 116.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(switch("md", "Medium", true).size(Size::Md))
                .child(switch("sm", "Compact", true).size(Size::Sm))
                .child(switch("sm-off", "Compact off", false).size(Size::Sm))
        })
    },
};

pub const STATES: Story = Story {
    component: "Switch",
    story: "States",
    width: 300.,
    height: 148.,
    build: |_, _| {
        element_fn(|_, _| {
            col()
                .child(switch("hover", "Hover", false).state(ControlState::Hover))
                .child(switch("focused", "Focused", true).state(ControlState::Focused))
                .child(switch("disabled", "Disabled", false).disabled(true))
                .child(switch("disabled-on", "Disabled on", true).disabled(true))
        })
    },
};

/// The web story paints its own dark canvas; compare it with `--theme dark` only.
pub const DARK_THEME: Story = Story {
    component: "Switch",
    story: "DarkTheme",
    width: 300.,
    height: 148.,
    build: |_, _| {
        element_fn(|_, cx| {
            col()
                .bg(cx.theme().color.canvas)
                .child(switch("auto-save", "Auto-save", false))
                .child(switch("power", "Power save mode", true))
                .child(switch("compact", "Compact", true).size(Size::Sm))
                .child(switch("disabled-on", "Disabled on", true).disabled(true))
        })
    },
};
