//! Gallery sections for `horizon-core` infra (cargo feature `infra`). Owned by the infra slice; see `crate::registry`.
//!
//! One page, `infra`: text fields, tooltips, a menu, the popover and modal primitives, list rows. Stateful demos
//! (fields, the echo, the dialog) are entities created once by the builder.

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Render, SharedString, Styled, Window, div, px,
};
use horizon_core::infra::anchor::Anchor;
use horizon_core::infra::list::sunken_highlight;
use horizon_core::infra::menu::{MenuOptions, open_menu};
use horizon_core::infra::overlay::{self, OverlayId};
use horizon_core::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

pub const SECTIONS: &[Section] = &[Section { id: "infra", title: "Fields & overlays", build: infra }];

fn row() -> Div {
    div().flex().flex_row().flex_wrap().items_center().gap(px(12.))
}

fn col(width: f32) -> Div {
    div().flex().flex_col().gap(px(12.)).w(px(width))
}

/// Shows the last value a field submitted.
struct Echo {
    text: SharedString,
}

impl Render for Echo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().color.fg_muted;
        Text::new(self.text.clone()).size(TextSize::Sm).color(muted)
    }
}

/// Overlay triggers come first so `measure infra --click X,Y` reaches them in the default 1200×800 window: Actions
/// at (320, 236), the context-menu area at (500, 236), the popover trigger at (287, 386), the dialog button at
/// (340, 520).
fn infra(page: &mut Page, window: &mut Window, cx: &mut App) {
    menus(page, cx);
    popover(page, window, cx);
    modal(page, window, cx);
    tooltips(page);
    text_fields(page, window, cx);
    list_rows(page, cx);
}

fn text_fields(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Text field", Some("A sunken well around gpui-base's editor: type, Enter submits, the × clears."));
    let echo = cx.new(|_| Echo { text: "Press Enter to submit".into() });
    let defaults = [
        cx.new(|cx| TextField::new("branch", window, cx).default_value("feature/rate-table")),
        cx.new(|cx| TextField::new("search", window, cx).placeholder("Search files").leading(IconName::Search)),
        cx.new(|cx| TextField::new("path", window, cx).mono(true).default_value("src/billing/RateTable.kt")),
        cx.new(|cx| {
            let echo = echo.clone();
            TextField::new("filter", window, cx).clearable(true).default_value("rate table").on_submit(move |value, _, cx| {
                let text = format!("Submitted “{value}”").into();
                echo.update(cx, |echo, cx| {
                    echo.text = text;
                    cx.notify();
                });
            })
        }),
    ];
    page.demo("Default", move |_, _| col(360.).children(defaults.iter().cloned()).child(echo.clone()));

    let states = [
        cx.new(|cx| TextField::new("hover", window, cx).state(ControlState::Hover).default_value("Hover")),
        cx.new(|cx| TextField::new("focused", window, cx).state(ControlState::Focused).default_value("Focused")),
        cx.new(|cx| TextField::new("disabled", window, cx).disabled(true).default_value("Disabled")),
    ];
    page.demo("States", move |_, _| col(360.).children(states.iter().cloned()));

    let sizes = [
        cx.new(|cx| TextField::new("sm", window, cx).size(FieldSize::Sm).default_value("Small")),
        cx.new(|cx| TextField::new("md", window, cx).default_value("Medium")),
        cx.new(|cx| TextField::new("lg", window, cx).size(FieldSize::Lg).default_value("Large")),
    ];
    page.demo("Sizes", move |_, _| col(360.).children(sizes.iter().cloned()));

    let validation = [
        cx.new(|cx| TextField::new("error", window, cx).validation(Validation::Error).default_value("feature/rate-table")),
        cx.new(|cx| TextField::new("warning", window, cx).validation(Validation::Warning).default_value("rate-table")),
        cx.new(|cx| TextField::new("success", window, cx).validation(Validation::Success).default_value("feature/rates")),
    ];
    page.demo("Validation", move |_, _| col(360.).children(validation.iter().cloned()));

    let slots = [
        cx.new(|cx| {
            TextField::new("command", window, cx)
                .placeholder("Search commands")
                .leading(IconName::Search)
                .empty_trailing(|_, _| Kbd::new(["⌘", "K"]))
        }),
        cx.new(|cx| {
            TextField::new("budget", window, cx)
                .default_value("2400")
                .mono(true)
                .trailing(|_, cx| Text::new("kWh").size(TextSize::Sm).color(cx.theme().color.fg_subtle))
        }),
    ];
    page.demo("Leading, trailing and empty-trailing slots", move |_, _| col(360.).children(slots.iter().cloned()));
}

fn tooltips(page: &mut Page) {
    page.heading("Tooltip", Some("Hover a control: 400 ms delay, instant while another tooltip shows; never takes the pointer."));
    page.demo("Sides and shortcuts", |_, _| {
        row()
            .child(
                Tooltip::new("tip-run", "Run tests")
                    .shortcut(["⌘", "R"])
                    .child(IconButton::new("tip-run-button", IconName::Play).label("Run tests")),
            )
            .child(
                Tooltip::new("tip-ask", "Ask Apollo")
                    .side(Side::Bottom)
                    .shortcut(["⌘", "I"])
                    .child(IconButton::new("tip-ask-button", IconName::Sparkles).label("Ask Apollo")),
            )
            .child(
                Tooltip::new("tip-deploy", "Deploys billing-service to staging")
                    .side(Side::Right)
                    .child(Button::new("tip-deploy-button", "Deploy").leading(IconName::Rocket)),
            )
    });
}

/// The web `DEFAULT_MENU_ITEMS`, plus a radio group and a disabled row.
fn menu_items() -> Vec<MenuItem> {
    vec![
        MenuItem::action("copy-path", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C"),
        MenuItem::action("copy-link", "Copy link").icon(IconName::Link),
        MenuItem::action("open-window", "Open in new window").icon(IconName::ExternalLink),
        MenuItem::submenu(
            "edit",
            "Edit",
            vec![
                MenuItem::action("rename", "Rename").shortcut("F2"),
                MenuItem::action("duplicate", "Duplicate").shortcut("⌘D"),
                MenuItem::action("move", "Move to…"),
            ],
        )
        .icon(IconName::Edit),
        MenuItem::separator("sep-1"),
        MenuItem::checkbox("wrap", "Wrap lines", true),
        MenuItem::label("sort-label", "Sort by"),
        MenuItem::radio("sort", "name", [("name", "Name"), ("modified", "Date modified")]),
        MenuItem::action("archive", "Archive").disabled(true),
        MenuItem::separator("sep-2"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true),
    ]
}

fn menus(page: &mut Page, _: &mut App) {
    page.heading("Menu", Some("Arrows, Home/End, typeahead, Enter, Right/Left for the submenu, Esc; the highlight glides."));
    page.demo("Dropdown and context menu", |window, cx| {
        let anchor = Anchor::keyed("menu-demo-anchor", window, cx);
        // The open menu's id: the trigger toggles it (a press on the trigger is not "outside" the menu).
        let open = window.use_keyed_state("menu-demo-open", cx, |_, _| None::<OverlayId>);
        let trigger_anchor = anchor.clone();
        row()
            .child(anchor.track(
                Button::new("menu-demo", "Actions").trailing(IconName::ChevronDown).on_click(move |event, window, cx| {
                    if let Some(id) = *open.read(cx) {
                        overlay::close(id, window, cx);
                        return;
                    }
                    let closed = open.downgrade();
                    let options = MenuOptions {
                        highlight_first: event.is_keyboard(),
                        keep_open_on: Some(trigger_anchor.clone()),
                        on_close: Some(Rc::new(move |_, _, cx| {
                            let _ = closed.update(cx, |open, _| *open = None);
                        })),
                        ..MenuOptions::default()
                    };
                    let opened = open_menu(trigger_anchor.clone(), menu_items(), options, window, cx).map(|(id, _)| id);
                    open.update(cx, |open, _| *open = opened);
                }),
            ))
            .child(
                div()
                    .id("context-menu-area")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(240.))
                    .h(px(64.))
                    .rounded(px(cx.theme().radius.card))
                    .border_1()
                    .border_dashed()
                    .border_color(cx.theme().color.line_strong)
                    .child(Text::new("Right-click here").size(TextSize::Sm).color(cx.theme().color.fg_muted))
                    .on_mouse_down(MouseButton::Right, |event, window, cx| {
                        open_menu(event.position, menu_items(), MenuOptions::default(), window, cx);
                    }),
            )
    });
}

fn popover(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Popover primitive", Some("Anchored panel: flips when it does not fit, outside press and Esc close it, focus returns."));
    let name = cx.new(|cx| TextField::new("popover-name", window, cx).placeholder("Filter name"));
    page.demo("Filter popover", move |_, _| {
        let name = name.clone();
        Popover::new("filter-popover", move |_, _| {
            col(256.)
                .child(Text::new("Filter").size(TextSize::Md).weight(gpui::FontWeight::MEDIUM))
                .child(name.clone())
                .child(div().flex().justify_end().gap(px(8.)).child(
                    Button::new("filter-reset", "Reset").variant(ButtonVariant::Ghost).size(horizon_core::Size::Sm),
                ))
        })
        .trigger_with(|toggle| {
            IconButton::new("filter-trigger", IconName::Filter)
                .label("Filter")
                .variant(ButtonVariant::Secondary)
                .on_click(move |_, window, cx| toggle.toggle(window, cx))
        })
    });
}

/// The modal demo's panel: a title, a field and two buttons that close it.
struct DialogDemo {
    field: Entity<TextField>,
    open: Rc<Cell<Option<OverlayId>>>,
}

impl Render for DialogDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (close, save) = (self.open.clone(), self.open.clone());
        surface(theme.depth.elevation[4].clone(), theme.radius.window)
            .flex()
            .flex_col()
            .gap(px(16.))
            .w(px(420.))
            .p(px(20.))
            .child(Text::new("Rename branch").size(TextSize::Lg).weight(gpui::FontWeight::SEMIBOLD))
            .child(self.field.clone())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(Button::new("dialog-cancel", "Cancel").variant(ButtonVariant::Ghost).on_click(move |_, window, cx| {
                        if let Some(id) = close.get() {
                            overlay::close(id, window, cx);
                        }
                    }))
                    .child(Button::new("dialog-save", "Save").variant(ButtonVariant::Primary).on_click(move |_, window, cx| {
                        if let Some(id) = save.get() {
                            overlay::close(id, window, cx);
                        }
                    })),
            )
    }
}

fn modal(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Modal primitive", Some("Scrim, focus trapped inside (Tab cycles), Esc or a scrim press closes it, focus returns."));
    let field = cx.new(|cx| TextField::new("dialog-name", window, cx).default_value("feature/rate-table"));
    let open: Rc<Cell<Option<OverlayId>>> = Rc::default();
    let dialog = cx.new(|_| DialogDemo { field: field.clone(), open: open.clone() });
    page.demo("Dialog", move |_, _| {
        let (dialog, field, open) = (dialog.clone(), field.clone(), open.clone());
        row().child(Button::new("dialog-open", "Rename branch…").on_click(move |_, window, cx| {
            let focus = field.read(cx).focus_handle(cx);
            let opened = overlay::open(Overlay::modal(dialog.clone()).focus(&focus), window, cx);
            open.set(opened);
        }))
    });
}

fn list_rows(page: &mut Page, cx: &mut App) {
    page.heading("List rows", Some("Rows in a tray; the highlighted row sinks like a pressed key."));
    let items = vec![
        MenuItem::action("inline-copy", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C"),
        MenuItem::action("inline-link", "Copy link").icon(IconName::Link),
        MenuItem::submenu("inline-edit", "Edit", vec![MenuItem::action("inline-rename", "Rename").shortcut("F2")])
            .icon(IconName::Edit),
        MenuItem::separator("inline-sep"),
        MenuItem::checkbox("inline-wrap", "Wrap lines", true),
        MenuItem::action("inline-delete", "Delete").icon(IconName::Trash).danger(true),
    ];
    let panel = cx.new(|cx| MenuPanel::inline(items, cx));
    page.demo("Menu panel, in place (hover: the highlight glides)", move |_, _| div().flex().child(panel.clone()));
    page.demo("Rows", |_, cx| {
        let theme = cx.theme();
        surface(theme.depth.tray.clone(), theme.radius.tray)
            .flex()
            .flex_col()
            .w(px(280.))
            .p(px(8.))
            .child(GroupLabel::new("Recent"))
            .child(ListRow::new("row-plain").child(Icon::new(IconName::GitBranch).size(px(16.))).label("feature/rate-table"))
            .child(ListRow::new("row-highlighted").highlighted(true).child(Icon::new(IconName::GitBranch).size(px(16.))).label("main"))
            .child(ListRow::new("row-disabled").disabled(true).child(Icon::new(IconName::GitBranch).size(px(16.))).label("release/2.4"))
            .child(ListRow::new("row-danger").danger(true).child(Icon::new(IconName::Trash).size(px(16.))).label("Delete branch"))
    });
    page.demo("Sunken highlight", |_, cx| div().w(px(264.)).child(sunken_highlight(cx.theme().space.list_row, cx)));
}
