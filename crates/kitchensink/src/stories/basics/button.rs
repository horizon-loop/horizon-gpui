//! Web preview stories `Button/*` and `IconButton/*` (`horizon-ui/.design-sync/previews/Button.tsx`,
//! `IconButton.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_core::Size;

/// Web: `display: flex; flex-wrap: wrap; align-items: center; gap: 12; padding: 16`.
fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(12.)).p(px(16.))
}

/// The web `DarkTheme` stories paint their own canvas.
fn canvas_row(cx: &gpui::App) -> Div {
    row().bg(cx.theme().color.canvas)
}

fn button(id: &'static str, label: &'static str, variant: ButtonVariant) -> Button {
    Button::new(id, label).variant(variant)
}

pub const VARIANTS: Story = Story {
    component: "Button",
    story: "Variants",
    width: 645.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row()
                .child(button("primary", "Run tests", ButtonVariant::Primary))
                .child(button("accent", "Accept", ButtonVariant::Accent))
                .child(button("secondary", "Cancel", ButtonVariant::Secondary))
                .child(button("soft", "Skip", ButtonVariant::Soft))
                .child(button("ghost", "Search", ButtonVariant::Ghost))
                .child(button("danger", "Delete", ButtonVariant::Danger))
                .child(button("ai", "Ask Apollo", ButtonVariant::Ai).leading(IconName::Sparkles))
        })
    },
};

pub const SIZES: Story = Story {
    component: "Button",
    story: "Sizes",
    width: 264.,
    height: 68.,
    build: |_, _| {
        element_fn(|_, _| {
            row()
                .child(button("sm", "Small", ButtonVariant::Primary).size(Size::Sm))
                .child(button("md", "Medium", ButtonVariant::Primary).size(Size::Md))
                .child(button("lg", "Large", ButtonVariant::Primary).size(Size::Lg))
        })
    },
};

pub const STATES: Story = Story {
    component: "Button",
    story: "States",
    width: 500.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            let key = |id, label| button(id, label, ButtonVariant::Secondary);
            row()
                .child(key("hover", "Hover").state(ControlState::Hover))
                .child(key("pressed", "Pressed").state(ControlState::Pressed))
                .child(key("focused", "Focused").state(ControlState::Focused))
                .child(key("disabled", "Disabled").disabled(true))
                .child(button("loading", "Deploying", ButtonVariant::Primary).loading(true))
        })
    },
};

pub const WITH_ICONS: Story = Story {
    component: "Button",
    story: "WithIcons",
    width: 465.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row()
                .child(button("run", "Run", ButtonVariant::Primary).leading(IconName::Play))
                .child(button("new", "New file", ButtonVariant::Secondary).leading(IconName::Plus))
                .child(button("search", "Search", ButtonVariant::Ghost).trailing_element(Kbd::new(["⌘", "K"])))
                .child(button("continue", "Continue", ButtonVariant::Accent).trailing(IconName::ArrowRight))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Button",
    story: "DarkTheme",
    width: 494.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_row(cx)
                .child(button("primary", "Run tests", ButtonVariant::Primary))
                .child(button("accent", "Accept", ButtonVariant::Accent))
                .child(button("secondary", "Cancel", ButtonVariant::Secondary))
                .child(button("danger", "Delete", ButtonVariant::Danger))
                .child(button("ai", "Ask Apollo", ButtonVariant::Ai).leading(IconName::Sparkles))
        })
    },
};

fn icon_button(id: &'static str, icon: IconName, label: &'static str) -> IconButton {
    IconButton::new(id, icon).label(label)
}

pub const ICON_VARIANTS: Story = Story {
    component: "IconButton",
    story: "Variants",
    width: 146.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row()
                .child(icon_button("settings", IconName::Settings, "Settings"))
                .child(icon_button("run", IconName::Play, "Run").variant(ButtonVariant::Secondary))
                .child(icon_button("ask", IconName::Sparkles, "Ask Apollo").variant(ButtonVariant::Ai))
        })
    },
};

pub const ICON_SELECTED: Story = Story {
    component: "IconButton",
    story: "Selected",
    width: 146.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row()
                .child(icon_button("filter", IconName::Filter, "Filter").selected(true))
                .child(icon_button("filter-key", IconName::Filter, "Filter").variant(ButtonVariant::Secondary).selected(true))
                .child(icon_button("pin", IconName::Pin, "Pin tab").selected(true))
        })
    },
};

pub const ICON_SIZES: Story = Story {
    component: "IconButton",
    story: "Sizes",
    width: 148.,
    height: 68.,
    build: |_, _| {
        element_fn(|_, _| {
            let refresh = |id, size| icon_button(id, IconName::Refresh, "Refresh").size(size).variant(ButtonVariant::Secondary);
            row().child(refresh("sm", Size::Sm)).child(refresh("md", Size::Md)).child(refresh("lg", Size::Lg))
        })
    },
};

pub const ICON_STATES: Story = Story {
    component: "IconButton",
    story: "States",
    width: 230.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            let settings = |id, label| icon_button(id, IconName::Settings, label);
            row()
                .child(settings("hover", "Hover").state(ControlState::Hover).variant(ButtonVariant::Secondary))
                .child(settings("pressed", "Pressed").state(ControlState::Pressed).variant(ButtonVariant::Secondary))
                .child(settings("focused", "Focused").state(ControlState::Focused))
                .child(settings("disabled", "Disabled").disabled(true))
                .child(settings("loading", "Loading").loading(true))
        })
    },
};

pub const ICON_DARK_THEME: Story = Story {
    component: "IconButton",
    story: "DarkTheme",
    width: 230.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_row(cx)
                .child(icon_button("settings", IconName::Settings, "Settings"))
                .child(icon_button("filter", IconName::Filter, "Filter").selected(true))
                .child(icon_button("run", IconName::Play, "Run").variant(ButtonVariant::Secondary))
                .child(icon_button("ask", IconName::Sparkles, "Ask Apollo").variant(ButtonVariant::Ai))
                .child(icon_button("disabled", IconName::Settings, "Disabled").disabled(true))
        })
    },
};
