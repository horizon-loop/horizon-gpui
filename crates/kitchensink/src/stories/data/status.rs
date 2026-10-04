//! Web preview stories `StatusDot/*` and `StatusPill/*` (`.design-sync/previews/StatusDot.tsx`, `StatusPill.tsx`).
//!
//! The web stories pulse / spin / shimmer where the web defaults say so; the Playwright shot catches those at an
//! arbitrary phase. The native stories keep the components' defaults too, so a story window animates like the web one;
//! `shot` renders the first frame.

use super::row;
use crate::registry::{Story, element_fn};
use gpui::{ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_data::prelude::*;

fn dot(status: DotStatus, label: &'static str) -> StatusDot {
    StatusDot::new(status).label(label)
}

pub const DOT_STATUSES: Story = Story {
    component: "StatusDot",
    story: "Statuses",
    width: 490.,
    height: 48.,
    build: |_, _| {
        element_fn(|_, _| {
            row(16.)
                .child(dot(DotStatus::Running, "Running").pulse(false))
                .child(dot(DotStatus::Success, "Deployed"))
                .child(dot(DotStatus::Warning, "Slow"))
                .child(dot(DotStatus::Error, "Failed"))
                .child(dot(DotStatus::Ai, "Apollo").pulse(false))
                .child(dot(DotStatus::Syncing, "Syncing").pulse(false))
                .child(dot(DotStatus::Idle, "Idle"))
        })
    },
};

pub const DOT_ONLY: Story = Story {
    component: "StatusDot",
    story: "DotOnly",
    width: 184.,
    height: 40.,
    build: |_, _| element_fn(|_, _| row(16.).children(DotStatus::ALL.map(|status| StatusDot::new(status).pulse(false)))),
};

pub const DOT_SERVICE_LIST: Story = Story {
    component: "StatusDot",
    story: "ServiceList",
    width: 230.,
    height: 126.,
    build: |_, _| {
        element_fn(|_, _| {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(10.))
                .p(px(16.))
                .child(dot(DotStatus::Success, "billing-api · eu-west"))
                .child(dot(DotStatus::Syncing, "invoice-worker · syncing 4 jobs").pulse(false))
                .child(dot(DotStatus::Error, "rate-engine · health check failed"))
                .child(dot(DotStatus::Ai, "Apollo · refactoring RateTable").pulse(false))
        })
    },
};

pub const DOT_DARK_THEME: Story = Story {
    component: "StatusDot",
    story: "DarkTheme",
    width: 414.,
    height: 48.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(16.)
                .bg(cx.theme().color.canvas)
                .child(dot(DotStatus::Running, "Running").pulse(false))
                .child(dot(DotStatus::Success, "Deployed"))
                .child(dot(DotStatus::Warning, "Slow"))
                .child(dot(DotStatus::Error, "Failed"))
                .child(dot(DotStatus::Ai, "Apollo").pulse(false))
                .child(dot(DotStatus::Idle, "Idle"))
        })
    },
};

pub const PILL_STATUSES: Story = Story {
    component: "StatusPill",
    story: "Statuses",
    width: 833.,
    height: 66.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(StatusPill::new(PillStatus::Ok, "Synced"))
                .child(StatusPill::new(PillStatus::Syncing, "Syncing"))
                .child(StatusPill::new(PillStatus::Warning, "Slow network"))
                .child(StatusPill::new(PillStatus::Error, "Sync error"))
                .child(StatusPill::new(PillStatus::Ai, "Apollo"))
                .child(StatusPill::new(PillStatus::Idle, "Idle"))
        })
    },
};

pub const PILL_WITH_DETAIL: Story = Story {
    component: "StatusPill",
    story: "WithDetail",
    width: 969.,
    height: 66.,
    build: |_, _| {
        element_fn(|_, _| {
            row(12.)
                .child(StatusPill::new(PillStatus::Ok, "Synced").detail("2 min ago"))
                .child(StatusPill::new(PillStatus::Syncing, "Offline").detail("4 queued"))
                .child(StatusPill::new(PillStatus::Error, "Build failed").detail("2 errors"))
                .child(StatusPill::new(PillStatus::Ai, "Apollo").detail("acting"))
        })
    },
};

pub const PILL_IN_STATUS_BAR: Story = Story {
    component: "StatusPill",
    story: "InStatusBar",
    width: 550.,
    height: 78.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let c = &theme.color;
            div().p(px(16.)).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .py(px(6.))
                    .px(px(12.))
                    .rounded(px(theme.radius.card))
                    .bg(c.surface)
                    .child(
                        div()
                            .font_family(theme.font.mono.clone())
                            .text_size(px(theme.text.sm.size))
                            .line_height(px(theme.text.sm.line_height))
                            .text_color(c.fg_muted)
                            .child("billing-service · main"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(StatusPill::new(PillStatus::Ai, "Apollo").detail("editing"))
                            .child(StatusPill::new(PillStatus::Ok, "Synced")),
                    ),
            )
        })
    },
};

pub const PILL_DARK_THEME: Story = Story {
    component: "StatusPill",
    story: "DarkTheme",
    width: 915.,
    height: 66.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(12.)
                .bg(cx.theme().color.canvas)
                .child(StatusPill::new(PillStatus::Ok, "Synced"))
                .child(StatusPill::new(PillStatus::Syncing, "Offline").detail("4 queued"))
                .child(StatusPill::new(PillStatus::Warning, "Slow network"))
                .child(StatusPill::new(PillStatus::Error, "Sync error"))
                .child(StatusPill::new(PillStatus::Ai, "Apollo").detail("acting"))
        })
    },
};
