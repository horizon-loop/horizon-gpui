//! `ai-usage` page (Context & usage): ContextMeter, ContextTray, TokenUsage. The compact meters come first, so
//! `measure ai-usage --click X,Y` can rest the pointer on one and open its breakdown card (hover, 400 ms).

use crate::registry::Page;
use gpui::{App, AppContext, Context, Div, IntoElement, ParentElement, Render, Styled, Window, div, px};
use horizon_chat::prelude::*;
use horizon_core::Size;
use horizon_core::prelude::*;

fn row() -> Div {
    div().flex().flex_wrap().items_center().gap(px(24.))
}

fn breakdown(files: u64, chat: u64, tools: u64) -> Vec<ContextBreakdown> {
    vec![
        ContextBreakdown::new("System", 6_000, CatColor::Cat1),
        ContextBreakdown::new("Files", files, CatColor::Cat2),
        ContextBreakdown::new("Chat", chat, CatColor::Cat3),
        ContextBreakdown::new("Tools", tools, CatColor::Cat4),
    ]
}

fn meter(id: &'static str, files: u64, chat: u64, tools: u64) -> ContextMeter {
    ContextMeter::new(id).used(6_000 + files + chat + tools).limit(200_000).breakdown(breakdown(files, chat, tools))
}

/// A meter the demo drives (files added and cleared), to show the 260 ms segment transition and the level colours.
struct LiveMeter {
    files: u64,
}

impl Render for LiveMeter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let step = |delta: i64| {
            cx.listener(move |this: &mut LiveMeter, _, _, cx| {
                this.files = (this.files as i64 + delta).clamp(0, 150_000) as u64;
                cx.notify();
            })
        };
        row()
            .child(div().w(px(420.)).child(meter("usage-live", self.files, 22_000, 4_200)))
            .child(Button::new("usage-live-minus", "Drop files").size(Size::Sm).on_click(step(-30_000)))
            .child(Button::new("usage-live-plus", "Add files").size(Size::Sm).on_click(step(30_000)))
    }
}

/// The host side of a tray: removing and pinning edit this list.
struct LiveTray {
    items: Vec<ContextItem>,
}

impl LiveTray {
    fn initial() -> Vec<ContextItem> {
        vec![
            ContextItem::new("rate-table", ContextKind::File, "RateTable.kt")
                .detail("billing/")
                .tokens(1200)
                .pinned(true),
            ContextItem::new("selection", ContextKind::Selection, "InvoiceService.kt:41-52")
                .detail("12 lines")
                .tokens(340)
                .file_kind(FileKind::Kotlin),
            ContextItem::new("lookup", ContextKind::Symbol, "RateTable.lookup").detail("function").tokens(90),
            ContextItem::new("notes", ContextKind::Url, "Rate table notes").detail("docs.example.com").tokens(2100),
            ContextItem::new("tests", ContextKind::Terminal, "Last test run")
                .detail("InvoiceServiceTest, 1 failed")
                .tokens(620),
        ]
    }
}

impl Render for LiveTray {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let remove = cx.listener(|this: &mut LiveTray, id: &gpui::SharedString, _, cx| {
            this.items.retain(|item| &item.id != id);
            cx.notify();
        });
        let entity = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                ContextTray::new("usage-tray", self.items.clone()).on_remove(move |id, window, cx| remove(id, window, cx)).on_pin_change(
                    move |id, pinned, _, cx| {
                        let _ = entity.update(cx, |this, cx| {
                            if let Some(item) = this.items.iter_mut().find(|item| &item.id == id) {
                                item.pinned = pinned;
                            }
                            cx.notify();
                        });
                    },
                ),
            )
            .child(div().flex().child(Button::new("usage-tray-reset", "Reset").size(Size::Sm).on_click(cx.listener(
                |this, _, _, cx| {
                    this.items = LiveTray::initial();
                    cx.notify();
                },
            ))))
    }
}

const HISTORY: [f32; 14] = [820., 940., 760., 1100., 1240., 980., 410., 360., 1180., 1320., 1450., 1210., 1560., 1420.];

pub fn build(page: &mut Page, _window: &mut Window, cx: &mut App) {
    page.note(
        "Context window meters, the context tray and spend. Hover a compact meter for its breakdown, a tray card for \
         its pin and remove buttons.",
    );

    page.heading("ContextMeter", Some("Segments by category; the label warns from 80% and turns danger from 95%."));
    // First demo row: `measure ai-usage --click 302,268` rests the pointer on the 42% meter and opens its card.
    page.demo("Compact (hover for the breakdown)", |_, _| {
        row()
            .gap(px(16.))
            .child(meter("usage-compact-ok", 52_000, 22_000, 4_200).compact(true))
            .child(meter("usage-compact-warn", 104_000, 47_000, 13_000).compact(true))
            .child(meter("usage-compact-full", 124_000, 52_000, 12_000).compact(true))
    });

    page.heading("ContextTray", Some("Cards with kind icon, label, detail and tokens; pin and remove show on hover."));
    let tray = cx.new(|_| LiveTray { items: LiveTray::initial() });
    page.demo("Row (remove and pin edit the list)", move |_, _| tray.clone());
    page.demo("Grid", |_, _| {
        div().w(px(640.)).child(
            ContextTray::new(
                "usage-grid",
                [
                    ContextItem::new("doc", ContextKind::Doc, "Ledger drift postmortem").detail("docs").tokens(3800),
                    ContextItem::new("image", ContextKind::Image, "rate-flow.png").detail("48 KB").tokens(480),
                    ContextItem::new("test", ContextKind::File, "InvoiceServiceIntegrationTest.kt")
                        .detail("billing/test/")
                        .tokens(5400)
                        .pinned(true),
                    ContextItem::new("run", ContextKind::Terminal, "Last test run").detail("1 failed").tokens(620),
                    ContextItem::new("notes", ContextKind::Url, "Rate table notes").detail("docs.example.com").tokens(2100),
                    ContextItem::new("sym", ContextKind::Symbol, "RateTable.lookup").detail("function").tokens(90),
                ],
            )
            .layout(ContextTrayLayout::Grid),
        )
    });

    page.heading("ContextMeter, full", Some("Header, segmented bar and legend; the compact card shows the same."));
    page.demo("Default", |_, _| div().w(px(448.)).child(meter("usage-ok", 52_000, 22_000, 4_200)));
    page.demo("Warning (85%)", |_, _| div().w(px(448.)).child(meter("usage-warn", 104_000, 47_000, 13_000)));
    page.demo("Almost full (97%)", |_, _| div().w(px(448.)).child(meter("usage-full", 124_000, 52_000, 12_000)));
    page.demo("No limit", |_, _| div().w(px(448.)).child(ContextMeter::new("usage-unlimited").used(31_400)));
    let live = cx.new(|_| LiveMeter { files: 52_000 });
    page.demo("Segment transition", move |_, _| live.clone());

    page.heading("TokenUsage", Some("Cost, budget bar (warning from 80%), token totals and a 14-day trend."));
    page.row(|_, _| {
        div()
            .flex()
            .items_start()
            .gap(px(16.))
            .child(
                div().w(px(260.)).child(
                    TokenUsage::new("usage-today")
                        .input(1_240_000)
                        .output(182_000)
                        .cached(640_000)
                        .cost(18.42)
                        .period("Today")
                        .history(HISTORY)
                        .budget(50.),
                ),
            )
            .child(
                div().w(px(260.)).child(
                    TokenUsage::new("usage-week")
                        .cost(42.5)
                        .budget(50.)
                        .history(HISTORY)
                        .period("This week")
                        .input(4_800_000)
                        .output(610_000)
                        .cached(2_200_000),
                ),
            )
            .child(
                div().w(px(260.)).child(
                    TokenUsage::new("usage-session")
                        .cost(7.86)
                        .currency("EUR")
                        .period("This session")
                        .input(412_000)
                        .output(58_000)
                        .cached(190_000),
                ),
            )
    });
}
