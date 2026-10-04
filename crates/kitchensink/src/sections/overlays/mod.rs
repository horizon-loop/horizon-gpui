//! Gallery sections for `horizon-overlays` (cargo feature `overlays`). Owned by the overlays slice; see `crate::registry`.
//!
//! One page, `overlays`: every overlay behind a trigger in the first rows, then an inline command palette over a few
//! hundred items. Stateful demos (fields, the palettes, the menu's checkbox and radio values) are entities created
//! once by the builder. Nothing animates at rest: overlays move only while they enter.
//!
//! `measure overlays --click X,Y` targets in the default 1200 x 800 window (CSS px, read off a shot): Rename file…
//! (327, 230), Delete files… (451, 230), Sheet (549, 230), Left sheet (638, 230), Bottom sheet (751, 230), more-actions
//! dropdown (287, 373), Due date dropdown (377, 373), filter popover (287, 544), branch popover (547, 544), command
//! palette (373, 654). The context menu opens on a right press at (597, 373); the hover card on hovering (383, 544).

use crate::registry::{Page, Section};
use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    div, px,
};
use horizon_core::prelude::*;
use horizon_overlays::{DEFAULT_TABS, context_menu_target, prelude::*};

pub const SECTIONS: &[Section] = &[Section { id: "overlays", title: "Overlays", build: overlays }];

fn row() -> Div {
    div().flex().flex_row().flex_wrap().items_center().gap(px(12.))
}

/// The dropdown demo's model: what its checkbox and radio rows show.
struct MenuModel {
    wrap: bool,
    minimap: bool,
    sort: SharedString,
    last: SharedString,
}

fn menu_items(model: &Entity<MenuModel>, cx: &App) -> Vec<MenuItem> {
    let state = model.read(cx);
    let set = |f: fn(&mut MenuModel, SharedString), value: &'static str| {
        let model = model.clone();
        move |_: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| {
                f(model, value.into());
                cx.notify();
            })
        }
    };
    let last = |model: &mut MenuModel, value: SharedString| model.last = value;
    let (wrap, minimap, sort) = (model.clone(), model.clone(), model.clone());
    vec![
        MenuItem::action("copy-path", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C").on_select(set(last, "Copied path")),
        MenuItem::action("copy-link", "Copy link").icon(IconName::Link).on_select(set(last, "Copied link")),
        MenuItem::action("open-window", "Open in new window").icon(IconName::ExternalLink).disabled(true),
        MenuItem::submenu(
            "edit",
            "Edit",
            vec![
                MenuItem::action("rename", "Rename").shortcut("F2").on_select(set(last, "Rename")),
                MenuItem::action("duplicate", "Duplicate").shortcut("⌘D").on_select(set(last, "Duplicate")),
                MenuItem::action("move", "Move to…").on_select(set(last, "Move to…")),
            ],
        )
        .icon(IconName::Edit),
        MenuItem::separator("s1"),
        MenuItem::checkbox("wrap", "Wrap lines", state.wrap).on_checked_change(move |value, _, cx| {
            wrap.update(cx, |model, cx| {
                model.wrap = value;
                cx.notify();
            })
        }),
        MenuItem::checkbox("minimap", "Minimap", state.minimap).on_checked_change(move |value, _, cx| {
            minimap.update(cx, |model, cx| {
                model.minimap = value;
                cx.notify();
            })
        }),
        MenuItem::label("sort-label", "Sort by"),
        MenuItem::radio("sort", state.sort.clone(), [("due", "Due date"), ("amount", "Amount"), ("customer", "Customer")])
            .on_value_change(move |value, _, cx| {
                sort.update(cx, |model, cx| {
                    model.sort = value;
                    cx.notify();
                })
            }),
        MenuItem::separator("s2"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true).on_select(set(last, "Deleted")),
    ]
}

/// Shows the menu model; its own small view, so a menu choice re-renders only this line.
impl Render for MenuModel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = format!(
            "{} · wrap {} · minimap {} · sort {}",
            self.last,
            if self.wrap { "on" } else { "off" },
            if self.minimap { "on" } else { "off" },
            self.sort
        );
        Text::new(text).size(TextSize::Sm).color(cx.theme().color.fg_muted)
    }
}

/// Three hundred extra palette entries beside the web defaults: files across a few packages.
fn palette_items() -> Vec<CommandItem> {
    const PACKAGES: [&str; 6] = ["billing", "ledger", "invoices", "rates", "payments", "reports"];
    const FILES: [(&str, FileKind); 5] =
        [("Service.kt", FileKind::Kotlin), ("Repository.kt", FileKind::Kotlin), ("routes.ts", FileKind::Ts), ("schema.sql", FileKind::Sql), ("config.json", FileKind::Json)];
    let mut items = default_command_items();
    for i in 0..300 {
        let package = PACKAGES[i % PACKAGES.len()];
        let (file, kind) = FILES[(i / PACKAGES.len()) % FILES.len()];
        let label = format!("{}{}{file}", capitalize(package), i / 30);
        items.push(
            CommandItem::new(SharedString::from(format!("w{i}")), SharedString::from(label))
                .group("Workspace")
                .kind(kind)
                .detail(SharedString::from(package)),
        );
    }
    items
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn overlays(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.note("Every overlay sits on the window's overlay host: Esc and outside presses close the top layer, focus returns to the trigger.");
    modals(page, window, cx);
    menus(page, cx);
    floating(page);
    palette(page, window, cx);
}

/// Web dialog footer: Cancel (ghost) and an action, both closing it.
fn footer(dialog: &DialogHandle, action: &'static str, variant: ButtonVariant) -> impl IntoElement + use<> {
    let (cancel, ok) = (dialog.clone(), dialog.clone());
    div()
        .flex()
        .gap(px(8.))
        .child(Button::new("cancel", "Cancel").variant(ButtonVariant::Ghost).on_click(move |_, window, cx| cancel.close(window, cx)))
        .child(Button::new("action", action).variant(variant).on_click(move |_, window, cx| ok.close(window, cx)))
}

fn opener(id: &'static str, label: &'static str) -> impl FnOnce(DialogHandle) -> Button {
    move |dialog| Button::new(id, label).on_click(move |_, window, cx| dialog.open(window, cx))
}

fn modals(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Dialog and sheet", Some("Modal: scrim, focus trapped inside (Tab cycles), the first field takes focus."));
    let name = cx.new(|cx| TextField::new("rename-field", window, cx).default_value("invoice-service.ts"));
    let workspace = cx.new(|cx| TextField::new("workspace-field", window, cx).default_value("kotlin-service"));
    let branch = cx.new(|cx| TextField::new("branch-field", window, cx).default_value("main"));
    page.row(move |_, cx| {
        let name_focus = name.read(cx).focus_handle(cx);
        let workspace_focus = workspace.read(cx).focus_handle(cx);
        let (name, workspace, branch) = (name.clone(), workspace.clone(), branch.clone());
        let sheet_body = move |_: &DialogHandle, _: &mut Window, _: &mut App| {
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .child(labelled("Workspace name", workspace.clone()))
                .child(labelled("Default branch", branch.clone()))
        };
        row()
            .child(
                Dialog::new("rename-dialog")
                    .title("Rename file")
                    .description("Update references in 4 files.")
                    .initial_focus(&name_focus)
                    .body(move |_, _, _| labelled("New name", name.clone()))
                    .footer(|dialog, _, _| footer(dialog, "Rename", ButtonVariant::Primary))
                    .trigger_with(opener("open-rename", "Rename file…")),
            )
            .child(
                Dialog::new("delete-dialog")
                    .size(DialogSize::Sm)
                    .dismissible(false)
                    .title("Delete 12 files?")
                    .description("This removes them from the working tree.")
                    .body(|_, _, cx| {
                        Text::new("Not dismissible: no close button; Escape and outside clicks are ignored.")
                            .size(TextSize::Base)
                            .color(cx.theme().color.fg_muted)
                    })
                    .footer(|dialog, _, _| footer(dialog, "Delete", ButtonVariant::Danger))
                    .trigger_with(opener("open-delete", "Delete files…")),
            )
            .child(
                Sheet::new("settings-sheet")
                    .title("Settings")
                    .description("Changes apply to this workspace.")
                    .initial_focus(&workspace_focus)
                    .body(sheet_body.clone())
                    .footer(|sheet, _, _| footer(sheet, "Save", ButtonVariant::Primary))
                    .trigger_with(opener("open-sheet-right", "Sheet")),
            )
            .child(
                Sheet::new("left-sheet")
                    .side(SheetSide::Left)
                    .width(320.)
                    .title("Settings")
                    .body(sheet_body)
                    .trigger_with(opener("open-sheet-left", "Left sheet")),
            )
            .child(
                Sheet::new("bottom-sheet")
                    .side(SheetSide::Bottom)
                    .title("Run details")
                    .description("billing-service · rate-table-refactor")
                    .body(|_, _, cx| Text::new("Checks passed in 4m 12s.").size(TextSize::Md).color(cx.theme().color.fg_muted))
                    .footer(|sheet, _, _| footer(sheet, "Rerun", ButtonVariant::Primary))
                    .trigger_with(opener("open-sheet-bottom", "Bottom sheet")),
            )
    });
}

/// A label above a control (web `FormField` look, kept local: the fields slice owns `FormField`).
fn labelled(label: &'static str, field: Entity<TextField>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(Text::new(label).size(TextSize::Sm).weight(gpui::FontWeight::MEDIUM))
        .child(field)
}

fn menus(page: &mut Page, cx: &mut App) {
    page.heading("Menus", Some("Arrows, Home/End, typeahead, Enter, Right/Left for submenus; right-click the dashed area."));
    let model = cx.new(|_| MenuModel { wrap: true, minimap: false, sort: "due".into(), last: "Nothing chosen".into() });
    let line = model.clone();
    page.row(move |_, cx| {
        let items = menu_items(&model, cx);
        let sort_items = vec![
            MenuItem::label("sort", "Sort invoices by"),
            MenuItem::radio("order", "due", [("due", "Due date"), ("amount", "Amount"), ("customer", "Customer")]),
            MenuItem::separator("s1"),
            MenuItem::checkbox("paid", "Show paid invoices", false),
        ];
        row()
            .child(DropdownMenu::new("more-menu", items.clone()))
            .child(DropdownMenu::new("sort-menu", sort_items).trigger_with(|menu| {
                Button::new("sort-trigger", "Due date")
                    .leading(IconName::SortDesc)
                    .trailing(IconName::ChevronDown)
                    .on_click(move |event, window, cx| menu.toggle(event.is_keyboard(), window, cx))
            }))
            .child(ContextMenu::new("context-menu", items).child(context_menu_target("context-target", "Right-click here", cx)))
    });
    page.row(move |_, _| line.clone());
}

fn floating(page: &mut Page) {
    page.heading("Popover and hover card", Some("Anchored panels: they flip when they do not fit; the hover card opens after 400 ms."));
    page.row(|_, _| {
        row()
            .child(
                Popover::new("filter-popover", |_, cx| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(Text::new("Filter").size(TextSize::Md).weight(gpui::FontWeight::MEDIUM))
                        .child(Checkbox::new("assigned").checked(true).label("Assigned to me"))
                        .child(Text::new("3 open, 12 closed").size(TextSize::Sm).color(cx.theme().color.fg_muted))
                })
                .side(Side::Right)
                .trigger_with(|toggle| {
                    IconButton::new("filter-trigger", IconName::Filter)
                        .label("Filter")
                        .variant(ButtonVariant::Secondary)
                        .on_click(move |_, window, cx| toggle.toggle(window, cx))
                }),
            )
            .child(hover_card())
            .child(
                Popover::new("branch-popover", |_, cx| {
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
                        .child(Button::new("compare", "Compare with main").size(Size::Sm))
                })
                .width(Some(240.))
                .trigger_with(|toggle| {
                    Button::new("branch-trigger", "rate-table-refactor")
                        .leading(IconName::GitBranch)
                        .on_click(move |_, window, cx| toggle.toggle(window, cx))
                }),
            )
    });
}

fn hover_card() -> HoverCard {
    const STATS: [(&str, &str); 3] = [("Uptime", "99.98%"), ("Latency", "42 ms"), ("Deploys", "18")];
    let card = HoverCard::new("service-card", |_, cx| {
        let theme = cx.theme();
        let (muted, subtle) = (theme.color.fg_muted, theme.color.fg_subtle);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .child(Text::new("payments-service").size(TextSize::Md).weight(gpui::FontWeight::SEMIBOLD))
                    .child(Text::new("Handles invoices, refunds and ledger sync.").size(TextSize::Md).color(muted)),
            )
            .child(div().flex().gap(px(8.)).children(STATS.map(|(label, value)| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(px(2.))
                    .child(Text::new(label).size(TextSize::Xs).color(subtle))
                    .child(Text::new(value).size(TextSize::Md).weight(gpui::FontWeight::MEDIUM))
            })))
    });
    #[cfg(feature = "data")]
    let card = card.trigger(horizon_data::prelude::ResourceChip::new("service-chip", "payments-service").on_click(|_, _, _| {}));
    #[cfg(not(feature = "data"))]
    let card = card.trigger(Tag::new("payments-service"));
    card
}

fn palette(page: &mut Page, window: &mut Window, cx: &mut App) {
    page.heading("Command palette", Some("⌘K or the button: fuzzy search over 320 items, Tab cycles the tabs, ↑↓ and Enter."));
    let items: std::rc::Rc<[CommandItem]> = palette_items().into();
    let modal = cx.new(|cx| {
        CommandPalette::new("palette", window, cx)
            .items(items.clone())
            .tabs(DEFAULT_TABS.into_iter().chain(["Workspace"]))
            .placeholder("Search files, symbols and actions")
    });
    page.row(move |_, _| {
        let open = modal.clone();
        row()
            .child(
                Button::new("open-palette", "Command palette")
                    .leading(IconName::Search)
                    .trailing_element(Kbd::new(["⌘", "K"]))
                    .on_click(move |_, window, cx| open.update(cx, |palette, cx| palette.open(window, cx))),
            )
            .child(modal.clone())
    });
    let inline = cx.new(|cx| {
        CommandPalette::new("inline-palette", window, cx)
            .items(items)
            .tabs(DEFAULT_TABS.into_iter().chain(["Workspace"]))
            .placeholder("Search files, symbols and actions")
            .default_query("rate")
            .hotkey(false)
            .inline(true)
    });
    page.demo("Inline (previews, embedded pickers)", move |_, _| inline.clone());
}
