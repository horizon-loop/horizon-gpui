//! Web preview stories `ButtonGroup/*`, `SplitButton/*`
//! (`horizon-ui/.design-sync/previews/ButtonGroup.tsx`, `SplitButton.tsx`).

use super::{canvas, row};
use crate::registry::{Story, element_fn};
use gpui::{ParentElement, Styled, div, px};
use horizon_actions::prelude::*;
use horizon_core::Size;
use horizon_core::prelude::*;

fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id, label)
}

fn day_week_month() -> ButtonGroup {
    ButtonGroup::new("range").attached(true).child(button("day", "Day")).child(button("week", "Week")).child(button("month", "Month"))
}

fn cancel_save() -> ButtonGroup {
    ButtonGroup::new("save")
        .child(button("cancel", "Cancel").variant(ButtonVariant::Ghost))
        .child(button("save", "Save").variant(ButtonVariant::Primary))
}

pub const GROUP_ATTACHED: Story = Story {
    component: "ButtonGroup",
    story: "Attached",
    width: 376.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(16.).child(day_week_month()).child(
                ButtonGroup::new("history")
                    .attached(true)
                    .size(Size::Sm)
                    .child(button("undo", "Undo").leading(IconName::Undo))
                    .child(button("redo", "Redo").leading(IconName::Redo)),
            )
        })
    },
};

pub const GROUP_SPACED: Story = Story {
    component: "ButtonGroup",
    story: "Spaced",
    width: 465.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(16.).child(cancel_save()).child(
                ButtonGroup::new("refactor")
                    .child(button("discard", "Discard changes").variant(ButtonVariant::Secondary))
                    .child(button("apply", "Apply refactor").variant(ButtonVariant::Accent).leading(IconName::Check)),
            )
        })
    },
};

pub const GROUP_DIALOG_FOOTER: Story = Story {
    component: "ButtonGroup",
    story: "DialogFooter",
    width: 392.,
    height: 122.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let sm = theme.text.sm;
            div().p(px(16.)).child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .w(px(360.))
                    .p(px(16.))
                    .rounded(px(theme.radius.card))
                    .bg(theme.color.surface)
                    .child(
                        div()
                            .text_size(px(sm.size))
                            .line_height(px(sm.line_height))
                            .text_color(theme.color.fg_muted)
                            .child("Rename RateTable to TariffTable in 14 files?"),
                    )
                    .child(
                        div().flex().justify_end().child(
                            ButtonGroup::new("footer")
                                .child(button("cancel", "Cancel").variant(ButtonVariant::Ghost))
                                .child(button("preview", "Preview").variant(ButtonVariant::Secondary))
                                .child(button("rename", "Rename").variant(ButtonVariant::Primary)),
                        ),
                    ),
            )
        })
    },
};

pub const GROUP_DARK_THEME: Story = Story {
    component: "ButtonGroup",
    story: "DarkTheme",
    width: 367.,
    height: 62.,
    build: |_, _| element_fn(|_, cx| canvas(row(16.), cx).child(day_week_month()).child(cancel_save())),
};

fn run_menu() -> [SplitMenuItem; 4] {
    [
        SplitMenuItem::new("Run tests").shortcut("⌘R"),
        SplitMenuItem::new("Run in watch mode"),
        SplitMenuItem::new("Debug").shortcut("⌘⇧D"),
        SplitMenuItem::new("Profile build"),
    ]
}

/// The web demo split button (`<SplitButton />`): "Run tests" with the run menu.
fn run(id: &'static str) -> SplitButton {
    SplitButton::new(id, "Run tests").menu(run_menu())
}

pub const SPLIT_VARIANTS: Story = Story {
    component: "SplitButton",
    story: "Variants",
    width: 374.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).child(run("primary")).child(run("secondary").variant(SplitVariant::Secondary)).child(
                SplitButton::new("deploy", "Deploy").variant(SplitVariant::Secondary).menu([
                    SplitMenuItem::new("Deploy to staging").shortcut("⌘D"),
                    SplitMenuItem::new("Deploy to production"),
                    SplitMenuItem::new("Roll back last release"),
                ]),
            )
        })
    },
};

pub const SPLIT_SIZES: Story = Story {
    component: "SplitButton",
    story: "Sizes",
    width: 393.,
    height: 68.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.).child(run("sm").size(Size::Sm)).child(run("md").size(Size::Md)).child(run("lg").size(Size::Lg))
        })
    },
};

pub const SPLIT_STATES: Story = Story {
    component: "SplitButton",
    story: "States",
    width: 389.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(run("hover").state(ControlState::Hover))
                .child(run("pressed").state(ControlState::Pressed).variant(SplitVariant::Secondary))
                .child(run("disabled").disabled(true))
        })
    },
};

pub const SPLIT_DARK_THEME: Story = Story {
    component: "SplitButton",
    story: "DarkTheme",
    width: 389.,
    height: 62.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas(row(12.), cx)
                .child(run("primary"))
                .child(run("secondary").variant(SplitVariant::Secondary))
                .child(run("disabled").disabled(true))
        })
    },
};
