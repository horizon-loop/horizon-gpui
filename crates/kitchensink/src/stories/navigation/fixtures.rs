//! Fixtures shared by the navigation stories and the gallery section (the web components' demo data). The section
//! includes this file with `#[path]` (the stories module is private to `crate::stories`).

#![allow(dead_code)]

use gpui::{AnyElement, App, Div, FontWeight, IntoElement, ParentElement, Styled, Window, div, prelude::*, px};
use horizon_core::prelude::*;
use horizon_data::{Avatar, AvatarSize, Presence};
use horizon_navigation::prelude::*;

pub fn avatar() -> Avatar {
    Avatar::new("Ada Lovelace").size(AvatarSize::S24).presence(Presence::Online)
}

/// The web `DEFAULT_ITEMS` (the demo accordion).
pub fn accordion_items() -> Vec<AccordionItem> {
    vec![
        AccordionItem::new("workspace", "Workspace")
            .icon(IconName::Edit)
            .meta("4 settings")
            .content("Font size 13 px, line height 1.5, ligatures on, wrap long lines off."),
        AccordionItem::new("appearance", "Appearance")
            .icon(IconName::Palette)
            .meta("Dark")
            .content("Theme follows the system. Density is compact. Reduce motion is off."),
        AccordionItem::new("shortcuts", "Shortcuts")
            .icon(IconName::Keyboard)
            .content("12 custom shortcuts. Open the command palette with ⌘K."),
        AccordionItem::new("agents", "Agents")
            .icon(IconName::Bot)
            .meta("Apollo Balanced")
            .content("Apollo asks before running commands and before writing outside the workspace."),
    ]
}

/// The story's `BILLING` items.
pub fn billing_items() -> Vec<AccordionItem> {
    vec![
        AccordionItem::new("rates", "Rate tables").icon(IconName::Table).meta("3 regions").content(
            "EU, US and APAC rate tables are versioned with the release. The RateTable refactor moved lookups out of InvoiceService.kt.",
        ),
        AccordionItem::new("retries", "Retry policy").icon(IconName::Refresh).meta("Exponential").content(
            "Failed charges retry 3 times with 30 s, 2 min and 10 min backoff before the invoice is marked past due.",
        ),
        AccordionItem::new("webhooks", "Webhooks")
            .icon(IconName::Api)
            .meta("2 endpoints")
            .content("invoice.paid and invoice.failed post to the billing-events queue."),
    ]
}

/// The web demo bar (`isDemo`): InvoiceService.kt, 3 hunks, More / Share / Accept.
pub fn demo_action_bar(id: &'static str) -> ActionBar {
    ActionBar::new(id).title("InvoiceService.kt").count("3 hunks").actions([
        ActionBarAction::new("more", "More", IconName::MoreHorizontal),
        ActionBarAction::new("share", "Share", IconName::Share),
        ActionBarAction::new("accept", "Accept", IconName::Check).confirm(true),
    ])
}

/// The web `DEFAULT_ITEMS`: kotlin-service › src › main › kotlin › InvoiceService.kt.
pub fn breadcrumb_items() -> Vec<BreadcrumbItem> {
    vec![
        BreadcrumbItem::new("kotlin-service").icon(IconName::Folder).href("#"),
        BreadcrumbItem::new("src").href("#"),
        BreadcrumbItem::new("main").href("#"),
        BreadcrumbItem::new("kotlin").href("#"),
        BreadcrumbItem::new("InvoiceService.kt").icon(IconName::FileCode),
    ]
}

/// `grid size-6 place-items-center rounded-hz-chip bg-hz-ink-fill text-hz-xs font-semibold text-hz-on-ink` "H".
pub fn logo(cx: &App) -> Div {
    let theme = cx.theme();
    let xs = theme.text.xs;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(theme.radius.chip))
        .when_some(theme.depth.ink.face.background(), |this, bg| this.bg(bg))
        .text_size(px(xs.size))
        .line_height(px(xs.line_height))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.color.on_ink)
        .child("H")
}

/// The web `DefaultHeader`: logo, workspace name and a switcher chevron (logo only in the rail).
pub fn default_header(collapsed: bool, _: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let c = theme.color;
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(8.))
        .when(collapsed, |this| this.justify_center())
        .child(logo(cx))
        .when(!collapsed, |this| {
            this.child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).text_color(c.fg).child("Horizon Loop"))
                .child(Icon::new(IconName::ChevronsUpDown).size(px(14.)).color(c.fg_subtle))
        })
        .into_any_element()
}

/// The web `DefaultFooter`: the signed-in user (avatar only in the rail).
pub fn default_footer(collapsed: bool, _: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let (c, xs) = (theme.color, theme.text.xs);
    div()
        .flex()
        .min_w_0()
        .items_center()
        .gap(px(8.))
        .when(collapsed, |this| this.justify_center())
        .child(avatar())
        .when(!collapsed, |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_color(c.fg).child("Ada Lovelace"))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(xs.size))
                            .line_height(px(xs.line_height))
                            .text_color(c.fg_subtle)
                            .child("ada@example.com"),
                    ),
            )
        })
        .into_any_element()
}

/// The web `DEFAULT_SECTIONS`.
pub fn default_sections() -> Vec<SidebarSection> {
    vec![
        SidebarSection::new("top").items([
            SidebarItem::new("new-chat", "New chat").icon(IconName::Plus),
            SidebarItem::new("search", "Search").icon(IconName::Search).shortcut(["⌘", "K"]),
        ]),
        SidebarSection::new("workspace").title("Workspace").items([
            SidebarItem::new("agents", "Agents").icon(IconName::Bot),
            SidebarItem::new("runs", "Runs").icon(IconName::Play),
            SidebarItem::new("datasets", "Datasets").icon(IconName::Database),
            SidebarItem::new("evals", "Evals").icon(IconName::Test),
        ]),
        SidebarSection::new("recents").title("Recents").items([
            SidebarItem::new("chat-flaky", "Fix flaky checkout test"),
            SidebarItem::new("chat-retry", "Explain retry backoff"),
            SidebarItem::new("chat-migration", "Draft schema migration plan"),
            SidebarItem::new("chat-cache", "Review cache invalidation"),
            SidebarItem::new("chat-query", "Profile a slow query"),
            SidebarItem::new("chat-release", "Summarize release notes"),
        ]),
    ]
}

/// The web `DEFAULT_STEPS` (also the story's `STEPS`).
pub fn default_steps() -> Vec<StepperStep> {
    vec![
        StepperStep::new("repo", "Connect repository").description("Pick where the code lives"),
        StepperStep::new("agent", "Configure agent").description("Model and instructions"),
        StepperStep::new("permissions", "Review permissions").description("What Apollo may touch"),
        StepperStep::new("launch", "Launch").description("Start the first run"),
    ]
}

/// The story's `ITEMS` (the web `DEFAULT_ITEMS`).
pub fn run_items() -> Vec<TabItem> {
    vec![
        TabItem::new("overview", "Overview"),
        TabItem::new("changes", "Changes").count(12),
        TabItem::new("checks", "Checks"),
        TabItem::new("files", "Files"),
    ]
}
