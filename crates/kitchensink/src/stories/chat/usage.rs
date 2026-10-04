//! Web preview stories `TokenUsage/*`, `ContextMeter/*` and `ContextTray/*`. The web components' demo content (a
//! bare `<TokenUsage />`, `<ContextMeter />`, `<ContextTray />`) is spelled out here (web `ai/fixtures.ts`,
//! `ContextMeter.tsx` defaults).

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;

/// Web `DEMO_TOKEN_HISTORY` (also the stories' `HISTORY`).
pub(crate) const HISTORY: [f32; 14] =
    [820., 940., 760., 1100., 1240., 980., 410., 360., 1180., 1320., 1450., 1210., 1560., 1420.];

/// The web `<TokenUsage />` demo.
pub(crate) fn demo_token_usage(id: &'static str) -> TokenUsage {
    TokenUsage::new(id)
        .input(1_240_000)
        .output(182_000)
        .cached(640_000)
        .cost(18.42)
        .period("Today")
        .history(HISTORY)
        .budget(50.)
}

/// Web `DEFAULT_BREAKDOWN` (`<ContextMeter />` demo, 84.2k of 200k).
pub(crate) fn demo_breakdown() -> [ContextBreakdown; 4] {
    [
        ContextBreakdown::new("System", 6_000, CatColor::Cat1),
        ContextBreakdown::new("Files", 52_000, CatColor::Cat2),
        ContextBreakdown::new("Chat", 22_000, CatColor::Cat3),
        ContextBreakdown::new("Tools", 4_200, CatColor::Cat4),
    ]
}

/// The web `<ContextMeter />` demo.
pub(crate) fn demo_meter(id: &'static str) -> ContextMeter {
    ContextMeter::new(id).used(84_200).limit(200_000).breakdown(demo_breakdown())
}

/// Story `WARN` breakdown (170k of 200k).
pub(crate) fn warn_breakdown() -> [ContextBreakdown; 5] {
    [
        ContextBreakdown::new("System", 6_000, CatColor::Cat1),
        ContextBreakdown::new("Files", 88_000, CatColor::Cat2),
        ContextBreakdown::new("Chat", 47_000, CatColor::Cat3),
        ContextBreakdown::new("Tools", 13_000, CatColor::Cat4),
        ContextBreakdown::new("Memory", 16_000, CatColor::Cat5),
    ]
}

/// Story `FULL` breakdown (194k of 200k).
pub(crate) fn full_breakdown() -> [ContextBreakdown; 6] {
    [
        ContextBreakdown::new("System", 6_000, CatColor::Cat1),
        ContextBreakdown::new("Files", 98_000, CatColor::Cat2),
        ContextBreakdown::new("Chat", 52_000, CatColor::Cat3),
        ContextBreakdown::new("Tools", 14_000, CatColor::Cat4),
        ContextBreakdown::new("Memory", 12_000, CatColor::Cat5),
        ContextBreakdown::new("Images", 12_000, CatColor::Cat6),
    ]
}

/// Web `DEMO_CONTEXT`.
pub(crate) fn demo_context() -> Vec<ContextItem> {
    vec![
        ContextItem::new("c1", ContextKind::File, "RateTable.kt")
            .detail("billing/")
            .tokens(1200)
            .file_kind(FileKind::Kotlin)
            .pinned(true),
        ContextItem::new("c2", ContextKind::Selection, "InvoiceService.kt:41-52")
            .detail("12 lines")
            .tokens(340)
            .file_kind(FileKind::Kotlin),
        ContextItem::new("c3", ContextKind::Symbol, "RateTable.lookup").detail("function").tokens(90),
        ContextItem::new("c4", ContextKind::Url, "Rate table notes").detail("docs.example.com").tokens(2100),
        ContextItem::new("c5", ContextKind::Terminal, "Last test run").detail("InvoiceServiceTest, 1 failed").tokens(620),
    ]
}

/// Story `ALL_KINDS`.
pub(crate) fn all_kinds() -> Vec<ContextItem> {
    vec![
        ContextItem::new("1", ContextKind::File, "RateTable.kt").detail("billing/").tokens(1200).pinned(true),
        ContextItem::new("2", ContextKind::Selection, "InvoiceService.kt:41-52").detail("12 lines").tokens(340),
        ContextItem::new("3", ContextKind::Symbol, "RateTable.lookup").detail("function").tokens(90),
        ContextItem::new("4", ContextKind::Url, "Rate table notes").detail("docs.example.com").tokens(2100),
        ContextItem::new("5", ContextKind::Doc, "Ledger drift postmortem").detail("docs").tokens(3800),
        ContextItem::new("6", ContextKind::Terminal, "Last test run").detail("1 failed").tokens(620),
        ContextItem::new("7", ContextKind::Image, "rate-flow.png").detail("48 KB").tokens(480),
        ContextItem::new("8", ContextKind::File, "InvoiceServiceIntegrationTest.kt")
            .detail("billing/test/")
            .tokens(5400)
            .pinned(true),
    ]
}

fn tray(items: Vec<ContextItem>, layout: ContextTrayLayout) -> ContextTray {
    ContextTray::new("tray", items).layout(layout).on_remove(|_, _, _| {}).on_pin_change(|_, _, _, _| {})
}

/// Web `box` of the ContextMeter stories: `flex column gap 20 padding 16 maxWidth 480`.
fn meter_box() -> Div {
    div().flex().flex_col().gap(px(20.)).p(px(16.)).max_w(px(480.))
}

pub const TOKEN_USAGE_TODAY: Story = Story {
    component: "TokenUsage",
    story: "Today",
    width: 224.,
    height: 296.,
    build: |_, _| element_fn(|_, _| div().p(px(16.)).child(demo_token_usage("usage"))),
};

pub const TOKEN_USAGE_NEAR_BUDGET: Story = Story {
    component: "TokenUsage",
    story: "NearBudget",
    width: 224.,
    height: 296.,
    build: |_, _| {
        element_fn(|_, _| {
            div().p(px(16.)).child(
                TokenUsage::new("usage")
                    .cost(42.5)
                    .budget(50.)
                    .history(HISTORY)
                    .period("This week")
                    .input(4_800_000)
                    .output(610_000)
                    .cached(2_200_000),
            )
        })
    },
};

pub const TOKEN_USAGE_NO_BUDGET: Story = Story {
    component: "TokenUsage",
    story: "NoBudget",
    width: 223.,
    height: 210.,
    build: |_, _| {
        element_fn(|_, _| {
            div().p(px(16.)).child(
                TokenUsage::new("usage")
                    .cost(7.86)
                    .currency("EUR")
                    .period("This session")
                    .input(412_000)
                    .output(58_000)
                    .cached(190_000),
            )
        })
    },
};

pub const TOKEN_USAGE_DARK_THEME: Story = Story {
    component: "TokenUsage",
    story: "DarkTheme",
    width: 224.,
    height: 312.,
    build: |_, _| {
        element_fn(|_, cx| {
            div().p(px(16.)).pb(px(32.)).bg(cx.theme().color.canvas).child(demo_token_usage("usage"))
        })
    },
};

pub const CONTEXT_METER_DEFAULT: Story = Story {
    component: "ContextMeter",
    story: "Default",
    width: 340.,
    height: 86.,
    build: |_, _| element_fn(|_, _| meter_box().child(demo_meter("meter"))),
};

pub const CONTEXT_METER_LEVELS: Story = Story {
    component: "ContextMeter",
    story: "Levels",
    width: 480.,
    height: 246.,
    build: |_, _| {
        element_fn(|_, cx| {
            let caption = |text: &'static str| Text::new(text).size(TextSize::Xs).color(cx.theme().color.fg_subtle);
            meter_box()
                .child(caption("85%: warning"))
                .child(ContextMeter::new("warn").limit(200_000).used(170_000).breakdown(warn_breakdown()))
                .child(caption("97%: almost out of context"))
                .child(ContextMeter::new("full").limit(200_000).used(194_000).breakdown(full_breakdown()))
        })
    },
};

pub const CONTEXT_METER_COMPACT: Story = Story {
    component: "ContextMeter",
    story: "Compact",
    width: 249.,
    height: 56.,
    build: |_, _| {
        element_fn(|_, _| {
            meter_box()
                .flex_row()
                .items_center()
                .gap(px(16.))
                .child(demo_meter("demo").compact(true))
                .child(ContextMeter::new("warn").compact(true).limit(200_000).used(170_000))
                .child(ContextMeter::new("full").compact(true).limit(200_000).used(194_000))
        })
    },
};

pub const CONTEXT_METER_COMPACT_BREAKDOWN: Story = Story {
    component: "ContextMeter",
    story: "CompactBreakdown",
    width: 480.,
    height: 190.,
    build: |_, _| {
        element_fn(|_, _| meter_box().pt(px(150.)).child(div().child(demo_meter("meter").compact(true).default_open(true))))
    },
};

pub const CONTEXT_METER_DARK_THEME: Story = Story {
    component: "ContextMeter",
    story: "DarkTheme",
    width: 480.,
    height: 178.,
    build: |_, _| {
        element_fn(|_, cx| {
            div().flex().flex_col().p(px(16.)).bg(cx.theme().color.canvas).child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .max_w(px(448.))
                    .child(demo_meter("demo"))
                    .child(ContextMeter::new("full").limit(200_000).used(194_000).breakdown(full_breakdown())),
            )
        })
    },
};

pub const CONTEXT_TRAY_ROW: Story = Story {
    component: "ContextTray",
    story: "Row",
    width: 1072.,
    height: 98.,
    build: |_, _| element_fn(|_, _| div().p(px(16.)).child(tray(demo_context(), ContextTrayLayout::Row))),
};

pub const CONTEXT_TRAY_GRID: Story = Story {
    component: "ContextTray",
    story: "Grid",
    width: 240.,
    height: 560.,
    build: |_, _| {
        element_fn(|_, _| div().p(px(16.)).max_w(px(660.)).child(tray(all_kinds(), ContextTrayLayout::Grid)))
    },
};

pub const CONTEXT_TRAY_DARK_THEME: Story = Story {
    component: "ContextTray",
    story: "DarkTheme",
    width: 240.,
    height: 444.,
    build: |_, _| {
        element_fn(|_, cx| {
            let mut items = all_kinds();
            items.truncate(6);
            div()
                .p(px(16.))
                .pb(px(32.))
                .bg(cx.theme().color.canvas)
                .child(div().max_w(px(628.)).child(tray(items, ContextTrayLayout::Grid)))
        })
    },
};
