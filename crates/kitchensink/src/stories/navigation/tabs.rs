//! Web preview stories `Tabs/*` and `TabPanel/*` (`horizon-ui/.design-sync/previews/Tabs.tsx`,
//! `TabPanel.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{App, Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;
use super::fixtures;

/// Web Tabs `pad`: `padding: 16; flex column; gap: 12`.
fn pad() -> Div {
    div().flex().flex_col().gap(px(12.)).p(px(16.))
}


fn run_panels() -> [TabPanel; 4] {
    [
        TabPanel::new("overview").child("Overview of the current run."),
        TabPanel::new("changes").child("12 files changed across 3 modules."),
        TabPanel::new("checks").child("All checks passed."),
        TabPanel::new("files").child("48 files in the working tree."),
    ]
}

pub const PILL: Story = Story {
    component: "Tabs",
    story: "Pill",
    width: 357.,
    height: 134.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(Tabs::new("run").aria_label("Run").items(fixtures::run_items()).default_value("changes").panels(run_panels()))
        })
    },
};

pub const UNDERLINE: Story = Story {
    component: "Tabs",
    story: "Underline",
    width: 357.,
    height: 136.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                Tabs::new("run")
                    .aria_label("Run")
                    .items(fixtures::run_items())
                    .variant(TabsVariant::Underline)
                    .default_value("checks")
                    .panels(run_panels()),
            )
        })
    },
};

pub const CLOSABLE_EDITOR_TABS: Story = Story {
    component: "Tabs",
    story: "ClosableEditorTabs",
    width: 422.,
    height: 64.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(
                Tabs::new("files")
                    .aria_label("Open files")
                    .variant(TabsVariant::Underline)
                    .size(TabsSize::Sm)
                    .default_value("invoice")
                    .items([
                        TabItem::new("invoice", "InvoiceService.kt").icon(IconName::FileCode).closable(true),
                        TabItem::new("rates", "RateTable.kt").icon(IconName::FileCode).closable(true),
                        TabItem::new("config", "build.config").icon(IconName::File).disabled(true),
                    ]),
            )
        })
    },
};

pub const WITH_ICONS_AND_COUNTS: Story = Story {
    component: "Tabs",
    story: "WithIconsAndCounts",
    width: 304.,
    height: 66.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(Tabs::new("workspace").aria_label("Workspace").default_value("runs").items([
                TabItem::new("agents", "Agents").icon(IconName::Bot),
                TabItem::new("runs", "Runs").icon(IconName::Play).count(4),
                TabItem::new("evals", "Evals").icon(IconName::Test),
            ]))
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Tabs",
    story: "DarkTheme",
    width: 357.,
    height: 114.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad()
                .bg(cx.theme().color.canvas)
                .child(Tabs::new("pill").aria_label("Run").items(fixtures::run_items()).default_value("changes"))
                .child(
                    Tabs::new("underline")
                        .aria_label("Run")
                        .items(fixtures::run_items())
                        .variant(TabsVariant::Underline)
                        .default_value("checks"),
                )
        })
    },
};

// TabPanel stories.

/// Web TabPanel `pad`: `padding: 16; width: 480`.
fn panel_pad() -> Div {
    div().flex().flex_col().p(px(16.)).w(px(480.))
}

fn review_items() -> Vec<TabItem> {
    vec![TabItem::new("changes", "Changes").count(3), TabItem::new("checks", "Checks"), TabItem::new("notes", "Notes")]
}

/// Web `row`: `flex items-center gap-2 py-1.5 text-hz-base text-hz-fg hz-hairline-b`.
fn file_row(icon: IconName, name: &'static str, delta: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    let (c, base) = (theme.color, theme.text.base);
    div()
        .relative()
        .text_size(px(base.size))
        .line_height(px(base.line_height))
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(6.))
        .text_color(c.fg)
        .child(Icon::new(icon).size(px(16.)).color(c.fg_muted))
        .child(name)
        .child(div().ml_auto().child(Text::new(delta).size(TextSize::Sm).color(c.fg_subtle)))
        .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(c.line))
}

fn check_row(icon: IconName, color: gpui::Hsla, text: &'static str) -> Div {
    div().flex().items_center().gap(px(8.)).child(Icon::new(icon).size(px(16.)).color(color)).child(text)
}

/// The story's `Panels`.
fn review_panels(cx: &App) -> [TabPanel; 3] {
    let c = cx.theme().color;
    [
        TabPanel::new("changes").child(
            div()
                .flex()
                .flex_col()
                .pt(px(8.))
                .child(file_row(IconName::FileCode, "InvoiceService.kt", "+24 −31", cx))
                .child(file_row(IconName::FileCode, "RateTable.kt", "+58 −0", cx))
                .child(file_row(IconName::FileText, "CHANGELOG.md", "+3 −0", cx)),
        ),
        TabPanel::new("checks").child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .pt(px(8.))
                .text_size(px(cx.theme().text.base.size))
                .line_height(px(cx.theme().text.base.line_height))
                .text_color(c.fg)
                .child(check_row(IconName::Success, c.success, "Unit tests · 412 passed"))
                .child(check_row(IconName::Success, c.success, "Lint · clean"))
                .child(check_row(IconName::Clock, c.fg_muted, "Integration · queued")),
        ),
        TabPanel::new("notes").child(
            div()
                .pt(px(8.))
                .text_size(px(cx.theme().text.base.size))
                .line_height(px(cx.theme().text.base.line_height))
                .text_color(c.fg_muted)
                .child("Apollo moved rate lookups into RateTable and kept the public API of InvoiceService unchanged."),
        ),
    ]
}

pub const ACTIVE_PANEL_CHANGES: Story = Story {
    component: "TabPanel",
    story: "ActivePanelChanges",
    width: 480.,
    height: 202.,
    build: |_, _| {
        element_fn(|_, cx| {
            panel_pad().child(
                Tabs::new("review")
                    .aria_label("Review")
                    .items(review_items())
                    .variant(TabsVariant::Underline)
                    .default_value("changes")
                    .panels(review_panels(cx)),
            )
        })
    },
};

pub const ACTIVE_PANEL_CHECKS: Story = Story {
    component: "TabPanel",
    story: "ActivePanelChecks",
    width: 480.,
    height: 180.,
    build: |_, _| {
        element_fn(|_, cx| {
            panel_pad().child(
                Tabs::new("review").aria_label("Review").items(review_items()).default_value("checks").panels(review_panels(cx)),
            )
        })
    },
};

pub const STANDALONE_PANEL: Story = Story {
    component: "TabPanel",
    story: "StandalonePanel",
    width: 480.,
    height: 102.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            // The caption is an inline span in a block: it sits on the 18px line box of the story's base text.
            panel_pad()
                .child(
                    div().h(px(theme.text.base.line_height)).pt(px(3.)).child(
                        Text::new("Outside Tabs, a TabPanel renders a plain tabpanel region")
                            .size(TextSize::Xs)
                            .color(theme.color.fg_subtle),
                    ),
                )
                .child(
                    div()
                        .mt(px(8.))
                        .rounded(px(theme.radius.card))
                        .bg(theme.color.surface)
                        .p(px(12.))
                        .text_color(theme.color.fg)
                        .child(TabPanel::new("overview").child("Overview of the current run.")),
                )
        })
    },
};

pub const PANEL_DARK_THEME: Story = Story {
    component: "TabPanel",
    story: "DarkTheme",
    width: 480.,
    height: 202.,
    build: |_, _| {
        element_fn(|_, cx| {
            panel_pad().bg(cx.theme().color.canvas).child(
                Tabs::new("review")
                    .aria_label("Review")
                    .items(review_items())
                    .variant(TabsVariant::Underline)
                    .default_value("changes")
                    .panels(review_panels(cx)),
            )
        })
    },
};
