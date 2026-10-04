//! Web preview stories `SegmentedControl/*`, `ToggleButton/*`
//! (`horizon-ui/.design-sync/previews/SegmentedControl.tsx`, `ToggleButton.tsx`).

use super::{canvas, column, row};
use crate::registry::{Story, element_fn};
use gpui::{ParentElement, SharedString};
use horizon_actions::prelude::*;
use horizon_core::Size;
use horizon_core::prelude::*;

fn options() -> [SegmentedOption; 3] {
    [SegmentedOption::new("code", "Code"), SegmentedOption::new("split", "Split"), SegmentedOption::new("preview", "Preview")]
}

fn icon_options() -> [SegmentedOption; 3] {
    [
        SegmentedOption::new("code", "Code").icon(IconName::FileCode),
        SegmentedOption::new("split", "Split").icon(IconName::PanelRight),
        SegmentedOption::new("preview", "Preview").icon(IconName::Image),
    ]
}

fn segmented(id: &'static str, label: &'static str, value: &'static str) -> SegmentedControl {
    SegmentedControl::new(id, options()).default_value(value).aria_label(label)
}

pub const SEGMENTED_SIZES: Story = Story {
    component: "SegmentedControl",
    story: "Sizes",
    width: 244.,
    height: 148.,
    build: |_, _| {
        element_fn(|_, _| {
            column(12.)
                .child(segmented("sm", "View small", "code").size(Size::Sm))
                .child(segmented("md", "View", "split"))
                .child(segmented("lg", "View large", "preview").size(Size::Lg))
        })
    },
};

pub const SEGMENTED_WITH_ICONS: Story = Story {
    component: "SegmentedControl",
    story: "WithIcons",
    width: 272.,
    height: 104.,
    build: |_, _| {
        element_fn(|_, _| {
            column(12.)
                .child(SegmentedControl::new("mode", icon_options()).default_value("code").aria_label("Editor mode"))
                .child(
                    SegmentedControl::new(
                        "range",
                        [
                            SegmentedOption::new("24h", "24h"),
                            SegmentedOption::new("7d", "7d"),
                            SegmentedOption::new("30d", "30d"),
                            SegmentedOption::new("90d", "90d").disabled(true),
                        ],
                    )
                    .default_value("7d")
                    .aria_label("Range"),
                )
        })
    },
};

pub const SEGMENTED_STATES: Story = Story {
    component: "SegmentedControl",
    story: "States",
    width: 212.,
    height: 188.,
    build: |_, _| {
        element_fn(|_, _| {
            column(12.)
                .child(segmented("hover", "Hover", "code").state(ControlState::Hover))
                .child(segmented("pressed", "Pressed", "code").state(ControlState::Pressed))
                .child(segmented("focused", "Focused", "code").state(ControlState::Focused))
                .child(segmented("disabled", "Disabled", "code").disabled(true))
        })
    },
};

pub const SEGMENTED_DARK_THEME: Story = Story {
    component: "SegmentedControl",
    story: "DarkTheme",
    width: 272.,
    height: 104.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas(column(12.), cx)
                .child(segmented("view", "View", "split"))
                .child(SegmentedControl::new("mode", icon_options()).default_value("code").aria_label("Editor mode"))
        })
    },
};

fn toggle(id: &'static str, label: &'static str) -> ToggleButton {
    ToggleButton::new(id, label)
}

pub const TOGGLE_OFF_AND_ON: Story = Story {
    component: "ToggleButton",
    story: "OffAndOn",
    width: 205.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).child(toggle("wrap", "Wrap")).child(toggle("case", "Match case").default_pressed(true))
        })
    },
};

pub const TOGGLE_WITH_ICONS: Story = Story {
    component: "ToggleButton",
    story: "WithIcons",
    width: 492.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(toggle("whitespace", "Show whitespace").leading(IconName::Eye).default_pressed(true))
                .child(toggle("pin", "Pin output").leading(IconName::Pin))
                .child(toggle("suggest", "Inline suggestions").leading(IconName::Sparkles))
        })
    },
};

pub const TOGGLE_SIZES: Story = Story {
    component: "ToggleButton",
    story: "Sizes",
    width: 260.,
    height: 68.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).children([Size::Sm, Size::Md, Size::Lg].map(|size| {
                ToggleButton::new(SharedString::from(format!("regex-{size:?}")), "Regex").size(size).default_pressed(true)
            }))
        })
    },
};

pub const TOGGLE_STATES: Story = Story {
    component: "ToggleButton",
    story: "States",
    width: 398.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(toggle("hover", "Hover").state(ControlState::Hover))
                .child(toggle("focused", "Focused").state(ControlState::Focused))
                .child(toggle("disabled", "Disabled").disabled(true))
                .child(toggle("disabled-on", "Disabled on").disabled(true).default_pressed(true))
        })
    },
};

pub const TOGGLE_DARK_THEME: Story = Story {
    component: "ToggleButton",
    story: "DarkTheme",
    width: 377.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas(row(12.), cx)
                .child(toggle("wrap", "Wrap"))
                .child(toggle("case", "Match case").default_pressed(true))
                .child(toggle("whitespace", "Show whitespace").leading(IconName::Eye).default_pressed(true))
        })
    },
};
