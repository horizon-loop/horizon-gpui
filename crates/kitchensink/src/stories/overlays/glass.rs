//! Native-only stories `Glass/*` (the web has no glass): floating panels over busy content, to look at panel glass
//! (`--panel-glass`, `ThemeOptions::panel_glass`) against the solid default. Shoot each with and without the flag:
//!
//! ```sh
//! kitchensink shot Glass/Menu menu.png --panel-glass [--theme dark]
//! ```
//!
//! The backdrop is dense on purpose: syntax-coloured code lines and category-coloured bars, so whatever a panel lets
//! through shows.

use super::{VIEWPORT, settled};
use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, ParentElement, Styled, div, px};
use horizon_core::infra::tooltip::tooltip_bubble;
use horizon_core::prelude::*;
use horizon_overlays::prelude::*;

/// Code-like lines the backdrop repeats.
const LINES: [&str; 6] = [
    "fn settle_invoice(ledger: &mut Ledger, rate: RateTable) -> Result<Invoice> {",
    "    let total = ledger.lines().map(|line| line.amount * rate.for_line(line)).sum();",
    "    // Customers in the EU pay VAT on the net amount; the rest pay none.",
    "    if customer.region == Region::Eu { total += vat(total, customer.country)?; }",
    "    ledger.post(Entry::new(\"invoice\", total, Utc::now())).await?;",
    "    Ok(Invoice { id: Uuid::new_v4(), total, due: today() + Days(30) })",
];

/// A window-filling layer of busy content: one row per 22px, a coloured bar, a code line, another bar.
fn busy(cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.color;
    let inks = [c.syn_keyword, c.syn_function, c.syn_comment, c.syn_type, c.syn_string, c.fg];
    let bars = [c.cat_1, c.cat_2, c.cat_3, c.cat_4, c.cat_5, c.cat_6, c.cat_7, c.cat_8];
    let mono = theme.font.mono.clone();
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(16.))
        .font_family(mono)
        .text_size(px(13.))
        .line_height(px(16.))
        .children((0..40).map(move |i| {
            let bar = |k: usize, w: f32| div().flex_none().w(px(w)).h(px(12.)).rounded(px(3.)).bg(bars[(i + k) % bars.len()]);
            div()
                .flex()
                .flex_row()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .whitespace_nowrap()
                .child(bar(0, 24. + 8. * (i % 4) as f32))
                .child(div().flex_none().text_color(inks[i % inks.len()]).child(LINES[i % LINES.len()]))
                .child(bar(3, 40.))
        }))
}

/// The story frame: canvas, the busy layer, then `content` on top.
fn frame(cx: &App) -> Div {
    div().relative().size_full().bg(cx.theme().color.canvas).child(busy(cx))
}

fn menu_items() -> Vec<MenuItem> {
    vec![
        MenuItem::action("copy-path", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C"),
        MenuItem::action("copy-link", "Copy link").icon(IconName::Link),
        MenuItem::submenu(
            "edit",
            "Edit",
            vec![
                MenuItem::action("rename", "Rename").shortcut("F2"),
                MenuItem::action("duplicate", "Duplicate").shortcut("⌘D"),
                MenuItem::action("move", "Move to…"),
            ],
        )
        .icon(IconName::Edit)
        .default_open(true),
        MenuItem::separator("s1"),
        MenuItem::checkbox("wrap", "Wrap lines", true),
        MenuItem::checkbox("minimap", "Minimap", false),
        MenuItem::separator("s2"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true),
    ]
}

/// A dropdown menu with its submenu open (two trays).
pub const MENU: Story = Story {
    component: "Glass",
    story: "Menu",
    width: 560.,
    height: 440.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| frame(cx).child(div().flex().items_start().p(px(48.)).child(DropdownMenu::new("menu", menu_items()).default_open(true))))
    },
};

/// A popover beside its trigger, and a tooltip bubble on the backdrop.
pub const POPOVER: Story = Story {
    component: "Glass",
    story: "Popover",
    width: 680.,
    height: 360.,
    build: |_, cx| {
        settled(cx);
        element_fn(|window, cx| {
            let popover = Popover::new("filter", |_, _| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(Text::new("Filter invoices").size(TextSize::Md).weight(gpui::FontWeight::SEMIBOLD))
                    .child(Text::new("Only open invoices due this month, across every region.").size(TextSize::Sm))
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
            });
            let tooltip = tooltip_bubble("Copy path".into(), &["⌘".into(), "⇧".into(), "C".into()], window, cx);
            frame(cx)
                .child(div().flex().items_start().p(px(48.)).child(popover))
                .child(div().absolute().left(px(48.)).bottom(px(48.)).child(tooltip))
        })
    },
};

/// A dialog over the scrim.
pub const DIALOG: Story = Story {
    component: "Glass",
    story: "Dialog",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            frame(cx).child(
                Dialog::new("archive")
                    .default_open(true)
                    .title("Archive 12 invoices?")
                    .description("They leave the open list; reports still count them.")
                    .body(|_, _, cx| {
                        Text::new("Customers keep their copies. You can restore archived invoices for 30 days.")
                            .size(TextSize::Md)
                            .color(cx.theme().color.fg_muted)
                    })
                    .footer(|dialog, _, _| {
                        let (cancel, ok) = (dialog.clone(), dialog.clone());
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                Button::new("cancel", "Cancel")
                                    .variant(ButtonVariant::Ghost)
                                    .on_click(move |_, window, cx| cancel.close(window, cx)),
                            )
                            .child(
                                Button::new("archive", "Archive")
                                    .variant(ButtonVariant::Primary)
                                    .on_click(move |_, window, cx| ok.close(window, cx)),
                            )
                    }),
            )
        })
    },
};

/// The command palette as a modal.
pub const PALETTE: Story = Story {
    component: "Glass",
    story: "Palette",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| {
        settled(cx);
        let palette = cx.new(|cx| {
            CommandPalette::new("palette", window, cx)
                .items(default_command_items())
                .placeholder("Search files, symbols and actions")
                .default_query("rate")
                .hotkey(false)
                .default_open(true)
        });
        element_fn(move |_, cx| frame(cx).child(palette.clone()))
    },
};
