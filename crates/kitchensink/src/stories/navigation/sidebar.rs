//! Web preview stories `Sidebar/*` (`horizon-ui/.design-sync/previews/Sidebar.tsx`).
//!
//! Each story's frame is `flex overflow-hidden rounded-hz-card bg-hz-canvas` at a fixed height; GPUI clips to
//! rectangles, so the sidebar rounds its own corners (`Sidebar::radius`).

use crate::registry::{Story, element_fn};
use gpui::{
    AnyElement, App, AppContext, Div, Entity, FontWeight, IntoElement, ParentElement, Styled, Window, div,
    px,
};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;
use super::fixtures;

/// Web `pad`: `padding: 16`.
fn pad() -> Div {
    div().flex().p(px(16.))
}

/// Web `frame`: a rounded canvas box of `height`.
fn frame(height: f32, sidebar: &Entity<Sidebar>, cx: &App) -> Div {
    let theme = cx.theme();
    div().flex().h(px(height)).rounded(px(theme.radius.card)).bg(theme.color.canvas).child(sidebar.clone())
}





/// The story's `SECTIONS`.
fn sections() -> Vec<SidebarSection> {
    vec![
        SidebarSection::new("top").items([
            SidebarItem::new("new-chat", "New chat").icon(IconName::Plus),
            SidebarItem::new("search", "Search").icon(IconName::Search).shortcut(["⌘", "K"]),
        ]),
        SidebarSection::new("workspace").title("Workspace").items([
            SidebarItem::new("agents", "Agents").icon(IconName::Bot),
            SidebarItem::new("runs", "Runs").icon(IconName::Play).badge("4"),
            SidebarItem::new("datasets", "Datasets").icon(IconName::Database),
            SidebarItem::new("evals", "Evals").icon(IconName::Test),
        ]),
        SidebarSection::new("recents").title("Recents").items([
            SidebarItem::new("r1", "Refactor InvoiceService rates"),
            SidebarItem::new("r2", "Explain retry backoff"),
            SidebarItem::new("r3", "Draft schema migration plan"),
        ]),
    ]
}

/// Story `HEADER`: logo and name.
fn header(_: bool, _: &mut Window, cx: &mut App) -> AnyElement {
    let c = cx.theme().color;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.fg)
        .child(fixtures::logo(cx))
        .child("Horizon Loop")
        .into_any_element()
}

/// Story `HEADER_RAIL`: the logo.
fn header_rail(_: bool, _: &mut Window, cx: &mut App) -> AnyElement {
    fixtures::logo(cx).into_any_element()
}

/// Story `FOOTER`: avatar and name.
fn footer(_: bool, _: &mut Window, cx: &mut App) -> AnyElement {
    let c = cx.theme().color;
    div().flex().items_center().gap(px(8.)).text_color(c.fg).child(fixtures::avatar()).child("Ada Lovelace").into_any_element()
}

/// Story `FOOTER_RAIL`: the avatar.
fn footer_rail(_: bool, _: &mut Window, _: &mut App) -> AnyElement {
    fixtures::avatar().into_any_element()
}

fn rail(cx: &mut App) -> Entity<Sidebar> {
    cx.new(|cx| {
        let radius = cx.theme().radius.card;
        Sidebar::new("rail", cx)
            .sections(sections().into_iter().take(2))
            .header(header_rail)
            .footer(footer_rail)
            .default_collapsed(true)
            .default_value("runs")
            .radius(radius)
    })
}

pub const DEFAULT: Story = Story {
    component: "Sidebar",
    story: "Default",
    width: 272.,
    height: 672.,
    build: |_, cx| {
        let sidebar = cx.new(|cx| {
            let radius = cx.theme().radius.card;
            Sidebar::new("sidebar", cx)
                .sections(fixtures::default_sections())
                .default_value("agents")
                .header(fixtures::default_header)
                .footer(fixtures::default_footer)
                .radius(radius)
        });
        element_fn(move |_, cx| pad().child(frame(640., &sidebar, cx)))
    },
};

pub const NESTED_PROJECTS: Story = Story {
    component: "Sidebar",
    story: "NestedProjects",
    width: 272.,
    height: 452.,
    build: |_, cx| {
        let sidebar = cx.new(|cx| {
            let radius = cx.theme().radius.card;
            Sidebar::new("projects", cx)
                .sections([SidebarSection::new("p").title("Projects").items([
                    SidebarItem::new("projects", "Projects").icon(IconName::Folder).default_open(true).children([
                        SidebarItem::new("billing-service", "billing-service"),
                        SidebarItem::new("web-console", "web-console"),
                        SidebarItem::new("rate-engine", "rate-engine"),
                    ]),
                    SidebarItem::new("pulls", "Pull requests").icon(IconName::GitPullRequest).badge("3"),
                    SidebarItem::new("settings", "Settings").icon(IconName::Settings).badge("2"),
                ])])
                .header(header)
                .footer(footer)
                .default_value("billing-service")
                .radius(radius)
        });
        element_fn(move |_, cx| pad().child(frame(420., &sidebar, cx)))
    },
};

pub const COLLAPSED_RAIL: Story = Story {
    component: "Sidebar",
    story: "CollapsedRail",
    width: 80.,
    height: 512.,
    build: |_, cx| {
        let sidebar = rail(cx);
        element_fn(move |_, cx| pad().child(frame(480., &sidebar, cx)))
    },
};

pub const DARK_THEME: Story = Story {
    component: "Sidebar",
    story: "DarkTheme",
    width: 336.,
    height: 552.,
    build: |_, cx| {
        let full = cx.new(|cx| {
            let radius = cx.theme().radius.card;
            Sidebar::new("sidebar", cx)
                .sections(sections())
                .header(header)
                .footer(footer)
                .default_value("runs")
                .radius(radius)
        });
        let rail = rail(cx);
        element_fn(move |_, cx| {
            pad().gap(px(16.)).bg(cx.theme().color.canvas).child(frame(520., &full, cx)).child(frame(520., &rail, cx))
        })
    },
};

/// Not a web story: status dots (live peers), a marked row beside the active one (the shown page and the open chat),
/// a title-row action ("New chat") and a second nesting level (a project's groups and pages), as the a design tool sidebar uses them.
pub const STATUS_MARKED_ACTIONS: Story = Story {
    component: "Sidebar",
    story: "StatusMarkedActions",
    width: 272.,
    height: 552.,
    build: |_, cx| {
        let sidebar = cx.new(|cx| {
            let radius = cx.theme().radius.card;
            Sidebar::new("status-marked", cx)
                .sections([
                    SidebarSection::new("projects").title("Projects").items([
                        SidebarItem::new("deck", "Apollo Deck").icon(IconName::Box).badge("3").default_open(true).children([
                            SidebarItem::new("main", "Main").default_open(true).children([
                                SidebarItem::new("cockpit", "Cockpit").icon(IconName::Layout),
                                SidebarItem::new("board", "Board by phase").icon(IconName::Layout),
                            ]),
                            SidebarItem::new("gates", "Gates").children([SidebarItem::new("verify", "Who verifies").icon(IconName::Layout)]),
                        ]),
                        SidebarItem::new("roadmap", "Roadmap").icon(IconName::FileCode),
                    ]),
                    SidebarSection::new("chats").title("Chats").action("new-chat", IconName::Plus, "New chat", |_, _| {}).items([
                        SidebarItem::new("c1", "AI-5930").icon(IconName::Bot).badge("2m").status(horizon_data::DotStatus::Ai).marked(true),
                        SidebarItem::new("c2", "apollo-fixer").icon(IconName::Bot).badge("1h").status(horizon_data::DotStatus::Success),
                        SidebarItem::new("c3", "old-session").icon(IconName::Bot).badge("Mon").status(horizon_data::DotStatus::Idle),
                    ]),
                ])
                .header(header)
                .footer(footer)
                .default_value("cockpit")
                .radius(radius)
        });
        element_fn(move |_, cx| pad().child(frame(520., &sidebar, cx)))
    },
};
