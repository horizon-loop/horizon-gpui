//! Web preview stories `ConfirmPopover/*`, `EmptyState/*`, `ErrorCard/*` and `Toaster/*`.

use crate::registry::{Story, element_fn};
use gpui::{App, Div, ParentElement, Styled, div, px};
use horizon_core::Tone;
use horizon_core::prelude::*;
use horizon_feedback::prelude::*;

/// Web `{ padding: 16, minHeight: 200 }`.
fn confirm_pad() -> Div {
    div().p(px(16.)).min_h(px(200.)).size_full().flex().items_start()
}

/// Web demo ConfirmPopover: a danger-text ghost trigger "Delete branch".
fn confirm_danger(cx: &App) -> ConfirmPopover {
    let trigger = Button::new("delete-branch", "Delete branch")
        .variant(ButtonVariant::Ghost)
        .text_color(cx.theme().color.danger_fg);
    ConfirmPopover::new("confirm-delete", trigger, "Delete branch feature/rate-table?")
        .description("This can't be undone.")
        .confirm_label("Delete")
        .default_open(true)
}

pub const CONFIRM_DANGER: Story = Story {
    component: "ConfirmPopover",
    story: "Danger",
    width: 320.,
    height: 200.,
    build: |_, _| element_fn(|_, cx| confirm_pad().child(confirm_danger(cx))),
};

pub const CONFIRM_ACCENT: Story = Story {
    component: "ConfirmPopover",
    story: "Accent",
    width: 320.,
    height: 200.,
    build: |_, _| {
        element_fn(|_, _| {
            confirm_pad().child(
                ConfirmPopover::new(
                    "confirm-merge",
                    Button::new("merge-branch", "Merge branch").variant(ButtonVariant::Secondary),
                    "Merge rate-table into main?",
                )
                .tone(ConfirmTone::Accent)
                .description("3 commits will be merged. Checks passed.")
                .confirm_label("Merge")
                .default_open(true),
            )
        })
    },
};

pub const CONFIRM_DARK_THEME: Story = Story {
    component: "ConfirmPopover",
    story: "DarkTheme",
    width: 320.,
    height: 200.,
    build: |_, _| element_fn(|_, cx| confirm_pad().bg(cx.theme().color.canvas).child(confirm_danger(cx))),
};

/// Web demo EmptyState.
fn empty_default() -> EmptyState {
    EmptyState::new()
        .icon(IconName::Inbox)
        .title("No problems found")
        .description("Run checks to analyze the project.")
        .actions(Button::new("run-checks", "Run checks").variant(ButtonVariant::Primary))
}

fn pad() -> Div {
    div().flex().items_start().p(px(16.))
}

pub const EMPTY_DEFAULT: Story = Story {
    component: "EmptyState",
    story: "Default",
    width: 292.,
    height: 276.,
    build: |_, _| element_fn(|_, _| pad().child(empty_default())),
};

pub const EMPTY_NO_RESULTS: Story = Story {
    component: "EmptyState",
    story: "NoResults",
    width: 232.,
    height: 174.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                EmptyState::new()
                    .size(EmptyStateSize::Sm)
                    .icon(IconName::Search)
                    .title("No results")
                    .description("Try a different search term."),
            )
        })
    },
};

pub const EMPTY_WITH_ACTIONS: Story = Story {
    component: "EmptyState",
    story: "WithActions",
    width: 400.,
    height: 294.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                EmptyState::new()
                    .icon(IconName::Bot)
                    .title("No agent runs yet")
                    .description("Start a run to have Apollo work on a task in this repository.")
                    .actions(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                Button::new("new-run", "New run")
                                    .variant(ButtonVariant::Ai)
                                    .leading(IconName::Sparkles),
                            )
                            .child(Button::new("guide", "Read the guide").variant(ButtonVariant::Ghost)),
                    ),
            )
        })
    },
};

pub const EMPTY_DARK_THEME: Story = Story {
    component: "EmptyState",
    story: "DarkTheme",
    width: 292.,
    height: 276.,
    build: |_, _| element_fn(|_, cx| pad().bg(cx.theme().color.canvas).child(empty_default())),
};

/// Web ErrorCard `DEFAULT_STACK`.
const STACK: &str = "InvoiceService.kt:42 — cannot find RateTable
    at com.example.billing.InvoiceService.price(InvoiceService.kt:42)
    at com.example.billing.InvoiceService.total(InvoiceService.kt:31)
    at com.example.billing.CheckoutController.submit(CheckoutController.kt:88)
    at com.example.http.Router.dispatch(Router.kt:57)
    at com.example.http.Server.handle(Server.kt:120)";

fn build_failed(id: &'static str) -> ErrorCard {
    ErrorCard::new(id, "Build failed").message("Cannot find RateTable").stack(STACK)
}

fn card_pad() -> Div {
    div().flex().flex_col().items_start().p(px(16.))
}

pub const ERROR_DEFAULT: Story = Story {
    component: "ErrorCard",
    story: "Default",
    width: 221.,
    height: 198.,
    build: |_, _| element_fn(|_, _| card_pad().child(build_failed("error"))),
};

pub const ERROR_STACK_EXPANDED: Story = Story {
    component: "ErrorCard",
    story: "StackExpanded",
    width: 603.,
    height: 314.,
    build: |_, _| element_fn(|_, _| card_pad().child(build_failed("error-open").default_open(true))),
};

pub const ERROR_WITH_ACTIONS: Story = Story {
    component: "ErrorCard",
    story: "WithActions",
    width: 291.,
    height: 170.,
    build: |_, _| {
        element_fn(|_, _| {
            card_pad().child(
                ErrorCard::new("sync", "Sync failed")
                    .message("The remote rejected the push.")
                    .on_retry(|_, _| {})
                    .on_report(|_, _| {}),
            )
        })
    },
};

pub const ERROR_DARK_THEME: Story = Story {
    component: "ErrorCard",
    story: "DarkTheme",
    width: 221.,
    height: 198.,
    build: |_, _| element_fn(|_, cx| card_pad().bg(cx.theme().color.canvas).child(build_failed("error"))),
};

/// Web `Toaster demo`: three static sample toasts in a column, `padding: 16px 16px 32px`.
fn toaster_demo() -> Div {
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .pt(px(16.))
        .px(px(16.))
        .pb(px(32.))
        .child(ToastCard::new(
            "d1",
            ToastOptions::new("Pushed 3 commits").description("main to origin/main").tone(Tone::Success),
        ))
        .child(ToastCard::new(
            "d2",
            ToastOptions::new("Apollo finished the refactor")
                .description("12 files changed. Review the diff.")
                .tone(Tone::Ai),
        ))
        .child(ToastCard::new(
            "d3",
            ToastOptions::new("Build failed")
                .description("Cannot find RateTable")
                .tone(Tone::Danger)
                .action("Open log", |_, _| {}),
        ))
}

pub const TOASTER_STACK: Story = Story {
    component: "Toaster",
    story: "Stack",
    width: 392.,
    height: 288.,
    build: |_, _| element_fn(|_, _| toaster_demo()),
};

pub const TOASTER_DARK_THEME: Story = Story {
    component: "Toaster",
    story: "DarkTheme",
    width: 392.,
    height: 288.,
    build: |_, _| element_fn(|_, cx| toaster_demo().bg(cx.theme().color.canvas)),
};
