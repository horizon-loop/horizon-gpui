//! Gallery section for `horizon-navigation` (cargo feature `navigation`). Owned by the navigation slice; see
//! `crate::registry`.
//!
//! One page, one short row per demo (the page is a virtualized list). Disclosures, the tab indicator, the stepper
//! connectors and the sidebar width animate only for a few hundred ms after input, so the page idles at 0 frames.
//! The sidebars are their own entities embedded `.cached(..)` at a fixed size: their hover glide re-renders only
//! them, not the page.

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, StyleRefinement, Styled,
    Window, div, px,
};
use horizon_core::prelude::*;
use horizon_navigation::prelude::*;

#[path = "../../stories/navigation/fixtures.rs"]
mod fixtures;

pub const SECTIONS: &[Section] = &[Section { id: "navigation", title: "Navigation", build: navigation }];

fn row() -> Div {
    div().flex().flex_wrap().items_start().gap(px(24.))
}

fn navigation(page: &mut Page, _window: &mut Window, cx: &mut App) {
    tabs_demos(page, cx);
    accordion_demos(page);
    collapsible_demos(page);
    breadcrumb_demos(page);
    pagination_demos(page, cx);
    stepper_demos(page);
    action_bar_demos(page);
    sidebar_demos(page, cx);
}

/// Closable editor tabs that really close: the open files live in this small view.
struct EditorTabs {
    open: Vec<(&'static str, &'static str)>,
    active: SharedString,
}

impl EditorTabs {
    const FILES: [(&'static str, &'static str); 4] = [
        ("invoice", "InvoiceService.kt"),
        ("rates", "RateTable.kt"),
        ("ledger", "Ledger.kt"),
        ("tests", "InvoiceServiceTest.kt"),
    ];
}

impl Render for EditorTabs {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.open.iter().map(|(value, label)| TabItem::new(*value, *label).icon(IconName::FileCode).closable(true));
        let tabs = Tabs::new("editor")
            .variant(TabsVariant::Underline)
            .size(TabsSize::Sm)
            .items(items)
            .value(self.active.clone())
            .on_value_change(cx.listener(|this, value: &SharedString, _, cx| {
                this.active = value.clone();
                cx.notify();
            }))
            .on_close(cx.listener(|this, value: &SharedString, _, cx| {
                let Some(index) = this.open.iter().position(|(v, _)| *v == value.as_ref()) else { return };
                this.open.remove(index);
                if this.active == *value {
                    let next = this.open.get(index).or(this.open.last());
                    this.active = next.map(|(v, _)| SharedString::from(*v)).unwrap_or_default();
                }
                cx.notify();
            }));
        let reset = Button::new("editor-reset", "Reopen all").variant(ButtonVariant::Ghost).size(Size::Sm).on_click(
            cx.listener(|this, _, _, cx| {
                this.open = EditorTabs::FILES.to_vec();
                cx.notify();
            }),
        );
        div().flex().items_center().gap(px(16.)).child(tabs).child(reset)
    }
}

fn tabs_demos(page: &mut Page, cx: &mut App) {
    page.heading("Tabs", Some("Pill and underline; the indicator glides. Arrow keys move and select, Home/End jump."));
    page.demo("Pill with panels", |_, _| {
        Tabs::new("pill").items(fixtures::run_items()).default_value("changes").panels([
            TabPanel::new("overview").child("Overview of the current run."),
            TabPanel::new("changes").child("12 files changed across 3 modules."),
            TabPanel::new("checks").child("All checks passed."),
            TabPanel::new("files").child("48 files in the working tree."),
        ])
    });
    page.demo("Underline", |_, _| {
        Tabs::new("underline").items(fixtures::run_items()).variant(TabsVariant::Underline).default_value("checks")
    });
    page.demo("Small, with icons, counts and a disabled tab", |_, _| {
        let items = || {
            [
                TabItem::new("agents", "Agents").icon(IconName::Bot),
                TabItem::new("runs", "Runs").icon(IconName::Play).count(4),
                TabItem::new("evals", "Evals").icon(IconName::Test),
                TabItem::new("archive", "Archive").icon(IconName::Inbox).disabled(true),
            ]
        };
        row()
            .child(Tabs::new("sm-pill").size(TabsSize::Sm).items(items()).default_value("runs"))
            .child(Tabs::new("sm-underline").size(TabsSize::Sm).variant(TabsVariant::Underline).items(items()).default_value("runs"))
    });
    let editor = cx.new(|_| EditorTabs { open: EditorTabs::FILES.to_vec(), active: "invoice".into() });
    page.demo("Closable editor tabs (Delete closes the focused tab)", move |_, _| editor.clone());
}

fn accordion_demos(page: &mut Page) {
    page.heading("Accordion", Some("Multiple (default) or single; content slides open, the chevron turns."));
    page.demo("Plain, multiple", |_, _| {
        div().w(px(420.)).child(Accordion::new("plain").items(fixtures::accordion_items()).default_value(["workspace"]))
    });
    page.demo("Card, single", |_, _| {
        div().w(px(420.)).child(
            Accordion::new("card")
                .items(fixtures::billing_items())
                .variant(AccordionVariant::Card)
                .kind(AccordionType::Single)
                .default_value(["retries"]),
        )
    });
}

fn collapsible_demos(page: &mut Page) {
    page.heading("Collapsible", Some("A settings row, a caps group header (PropertyGrid) and an inline link (ErrorCard)."));
    page.demo("Variants", |_, cx| {
        let muted = cx.theme().color.fg_muted;
        let body = move |text: &'static str| div().px(px(8.)).py(px(4.)).text_color(muted).child(text);
        row()
            .child(
                div().w(px(320.)).child(
                    Collapsible::new("advanced")
                        .title("Advanced options")
                        .meta("3 options")
                        .default_open(true)
                        .child(body("Timeout 30 s · Retries 3 · Verbose logging off")),
                ),
            )
            .child(
                div().w(px(280.)).flex().flex_col().child(
                    Collapsible::new("layout")
                        .variant(CollapsibleVariant::Caps)
                        .title("Layout")
                        .default_open(true)
                        .child(body("Width 320 · Height auto · Padding 16")),
                )
                .child(Collapsible::new("typography").variant(CollapsibleVariant::Caps).title("Typography").child(body("Inter 13 / 20"))),
            )
            .child(
                Collapsible::new("details")
                    .variant(CollapsibleVariant::Link)
                    .title("Show details")
                    .child(body("2 call sites updated, 1 deprecated helper removed.")),
            )
    });
}

fn breadcrumb_demos(page: &mut Page) {
    page.heading("Breadcrumbs", Some("Long paths fold their middle into a menu."));
    page.demo("Collapsed (max 4) and all items", |_, _| {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(Breadcrumbs::new("folded").items(fixtures::breadcrumb_items()))
            .child(Breadcrumbs::new("all").items(fixtures::breadcrumb_items()).max_items(10))
            .child(Breadcrumbs::new("all-sm").items(fixtures::breadcrumb_items()).max_items(10).size(BreadcrumbsSize::Sm))
    });
}

/// A controlled pagination with its page shown beside it.
struct PagedList {
    page: usize,
}

impl Render for PagedList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().color.fg_muted;
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(Pagination::new("controlled").page(self.page).page_count(40).siblings(2).on_page_change(cx.listener(
                |this, page: &usize, _, cx| {
                    this.page = *page;
                    cx.notify();
                },
            )))
            .child(Text::new(format!("Rows {}–{} of 800", (self.page - 1) * 20 + 1, self.page * 20)).color(muted))
    }
}

fn pagination_demos(page: &mut Page, cx: &mut App) {
    page.heading("Pagination", Some("First and last always present; the current page is sunken."));
    page.demo("Uncontrolled, few pages", |_, _| {
        row()
            .child(Pagination::new("default").default_page(3).page_count(12))
            .child(Pagination::new("few").default_page(2).page_count(4))
    });
    let paged = cx.new(|_| PagedList { page: 10 });
    page.demo("Controlled, wider siblings", move |_, _| paged.clone());
}

fn stepper_demos(page: &mut Page) {
    page.heading("Stepper", Some("Back and Next advance; done steps are buttons back to them."));
    page.demo("Wizard", |_, _| div().w(px(720.)).child(Stepper::new("wizard").steps(fixtures::default_steps()).default_current(1)));
}

fn action_bar_demos(page: &mut Page) {
    page.heading("ActionBar", Some("A tray pill of keys acting on a selection."));
    page.demo("Default", |_, _| div().w(px(528.)).child(fixtures::demo_action_bar("bar")));
    page.demo("Selection actions", |_, _| {
        div().w(px(528.)).child(ActionBar::new("selection").title("RateTable.kt").count("5 hunks").actions([
            ActionBarAction::new("copy", "Copy", IconName::Copy),
            ActionBarAction::new("discard", "Discard", IconName::Trash),
            ActionBarAction::new("stage", "Stage", IconName::Check).confirm(true),
        ]))
    });
}

fn sidebar_entity(collapsed: bool, cx: &mut App) -> Entity<Sidebar> {
    cx.new(|cx| {
        let radius = cx.theme().radius.card;
        Sidebar::new(if collapsed { "rail" } else { "sidebar" }, cx)
            .sections(
                [SidebarSection::new("p").title("Projects").items([
                    SidebarItem::new("projects", "Projects").icon(IconName::Folder).default_open(true).children([
                        SidebarItem::new("billing-service", "billing-service"),
                        SidebarItem::new("web-console", "web-console"),
                        SidebarItem::new("rate-engine", "rate-engine"),
                    ]),
                    SidebarItem::new("pulls", "Pull requests").icon(IconName::GitPullRequest).badge("3"),
                    SidebarItem::new("search", "Search").icon(IconName::Search).shortcut(["⌘", "K"]),
                ])]
                .into_iter()
                .chain(fixtures::default_sections().into_iter().skip(1).take(1)),
            )
            .header(fixtures::default_header)
            .footer(fixtures::default_footer)
            .default_value("billing-service")
            .default_collapsed(collapsed)
            .radius(radius)
    })
}

fn sidebar_demos(page: &mut Page, cx: &mut App) {
    page.heading("Sidebar", Some("Nested rows, one gliding highlight, a collapsible rail with tooltips."));
    let expanded = sidebar_entity(false, cx);
    let rail = sidebar_entity(true, cx);
    page.demo("Expanded and rail (the panel button toggles)", move |_, _| {
        let frame = |sidebar: &Entity<Sidebar>| {
            div()
                .flex()
                .w(px(240.))
                .h(px(420.))
                .child(sidebar.clone().cached(StyleRefinement::default().w(px(240.)).h(px(420.))))
        };
        row().child(frame(&expanded)).child(frame(&rail))
    });
}
