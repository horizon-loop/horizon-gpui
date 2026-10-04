//! Web preview stories `Popover/*` (`horizon-ui/.design-sync/previews/Popover.tsx`) for core's styled
//! `Popover`. The panel overflows the web story box: shoot as `Popover/Default@400,Popover/ArrowCentered@560,
//! Popover/BelowTrigger@300,Popover/DarkTheme@400`.

use super::{settled, stage};
use crate::registry::{Story, element_fn};
use gpui::{IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;

/// The zero-prop web demo: a "Filter" icon button opening Status select, a checkbox and Reset / Apply.
#[cfg(feature = "fields")]
fn filter(_: &mut gpui::Window, cx: &mut gpui::App) -> crate::registry::ElementFn {
    use gpui::AppContext;
    use horizon_fields::prelude::*;
    settled(cx);
    let status = cx.new(|cx| {
        Select::new("status", cx)
            .options([SelectOption::new("open", "Open"), SelectOption::new("closed", "Closed")])
            .default_value("open")
    });
    element_fn(move |_, cx| {
        let status = status.clone();
        stage(480., cx).child(
            Popover::new("filter", move |_, _| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(FormField::new().label("Status").child(status.clone()))
                    .child(Checkbox::new("assigned").checked(true).label("Assigned to me"))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(Button::new("reset", "Reset").variant(ButtonVariant::Ghost).size(Size::Sm))
                            .child(Button::new("apply", "Apply").variant(ButtonVariant::Primary).size(Size::Sm)),
                    )
            })
            .side(Side::Right)
            .default_open(true)
            .trigger_with(|toggle| {
                IconButton::new("filter-trigger", IconName::Filter)
                    .label("Filter")
                    .variant(ButtonVariant::Secondary)
                    .on_click(move |_, window, cx| toggle.toggle(window, cx))
            }),
        )
    })
}

#[cfg(feature = "fields")]
pub const DEFAULT: Story = Story { component: "Popover", story: "Default", width: 400., height: 480., build: filter };

#[cfg(all(feature = "fields", feature = "choice"))]
pub const ARROW_CENTERED: Story = Story {
    component: "Popover",
    story: "ArrowCentered",
    width: 560.,
    height: 480.,
    build: |window, cx| {
        use gpui::{AppContext, Focusable};
        use horizon_choice::prelude::*;
        use horizon_fields::prelude::*;
        settled(cx);
        let scope = cx.new(|cx| TextField::new("scope", window, cx).default_value("src/billing"));
        element_fn(move |_, cx| {
            let (content, selected) = (scope.clone(), scope.clone());
            let focus = scope.read(cx).focus_handle(cx);
            stage(480., cx).pt(px(120.)).child(
                Popover::new("scope", move |_, _| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(FormField::new().label("Search in").child(content.clone()))
                        .child(Switch::new("tests").checked(true).label("Include tests"))
                })
                .side(Side::Right)
                .align(Align::Center)
                .arrow(true)
                .default_open(true)
                // Web Radix autofocus (`select: true`): the field takes focus with its text selected.
                .initial_focus(InitialFocus::Handle(focus))
                .on_open_change(move |open, window, cx| {
                    if open {
                        let input = selected.read(cx).input().clone();
                        input.update(cx, |input, cx| input.select_all(window, cx));
                    }
                })
                .trigger_with(|toggle| {
                    Button::new("scope-trigger", "Filter")
                        .variant(ButtonVariant::Secondary)
                        .leading(IconName::Filter)
                        .on_click(move |_, window, cx| toggle.toggle(window, cx))
                }),
            )
        })
    },
};

pub const BELOW_TRIGGER: Story = Story {
    component: "Popover",
    story: "BelowTrigger",
    width: 300.,
    height: 480.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            stage(480., cx).child(
                Popover::new("branch", |_, cx| {
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(10.))
                        .child(
                            Text::new("3 commits ahead of main. Checks passed 4 minutes ago.")
                                .size(TextSize::Sm)
                                .color(cx.theme().color.fg_muted),
                        )
                        .child(Button::new("compare", "Compare with main").size(Size::Sm).variant(ButtonVariant::Secondary))
                })
                .side(Side::Bottom)
                .width(Some(240.))
                .default_open(true)
                .trigger_with(|toggle| {
                    Button::new("branch-trigger", "rate-table-refactor")
                        .variant(ButtonVariant::Secondary)
                        .leading(IconName::GitBranch)
                        .on_click(move |_, window, cx| toggle.toggle(window, cx))
                })
                .into_any_element(),
            )
        })
    },
};

#[cfg(feature = "fields")]
pub const DARK_THEME: Story = Story { component: "Popover", story: "DarkTheme", width: 400., height: 480., build: filter };
