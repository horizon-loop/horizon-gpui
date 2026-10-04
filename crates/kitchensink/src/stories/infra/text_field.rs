//! Web preview stories `TextField/*` (`horizon-ui/.design-sync/previews/TextField.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{AppContext, Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// Web: `display: flex; flex-direction: column; gap: 12; padding: 16; width: 360`.
fn col() -> Div {
    div().flex().flex_col().gap(px(12.)).p(px(16.)).w(px(360.))
}

pub const DEFAULT: Story = Story {
    component: "TextField",
    story: "Default",
    width: 360.,
    height: 204.,
    build: |window, cx| {
        let fields = [
            cx.new(|cx| TextField::new("branch", window, cx).default_value("feature/rate-table")),
            cx.new(|cx| TextField::new("search", window, cx).placeholder("Search files").leading(IconName::Search)),
            cx.new(|cx| TextField::new("path", window, cx).mono(true).default_value("src/billing/RateTable.kt")),
            cx.new(|cx| TextField::new("filter", window, cx).clearable(true).default_value("rate table")),
        ];
        element_fn(move |_, _| col().children(fields.iter().cloned()))
    },
};

pub const STATES: Story = Story {
    component: "TextField",
    story: "States",
    width: 360.,
    height: 158.,
    build: |window, cx| {
        let fields = [
            cx.new(|cx| TextField::new("hover", window, cx).state(ControlState::Hover).default_value("Hover")),
            cx.new(|cx| TextField::new("focused", window, cx).state(ControlState::Focused).default_value("Focused")),
            cx.new(|cx| TextField::new("disabled", window, cx).disabled(true).default_value("Disabled")),
        ];
        element_fn(move |_, _| col().children(fields.iter().cloned()))
    },
};

pub const SIZES: Story = Story {
    component: "TextField",
    story: "Sizes",
    width: 360.,
    height: 156.,
    build: |window, cx| {
        let fields = [
            cx.new(|cx| TextField::new("sm", window, cx).size(FieldSize::Sm).default_value("Small")),
            cx.new(|cx| TextField::new("md", window, cx).size(FieldSize::Md).default_value("Medium")),
            cx.new(|cx| TextField::new("lg", window, cx).size(FieldSize::Lg).default_value("Large")),
        ];
        element_fn(move |_, _| col().children(fields.iter().cloned()))
    },
};
