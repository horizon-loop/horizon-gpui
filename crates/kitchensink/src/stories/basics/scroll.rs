//! Web preview stories `ScrollArea/*` and `SplitPane/*`
//! (`horizon-ui/.design-sync/previews/ScrollArea.tsx`, `SplitPane.tsx`).

use crate::registry::{Story, element_fn};
use gpui::{App, BoxShadow, Div, HighlightStyle, Hsla, ParentElement, SharedString, Styled, StyledText, div, px};
use horizon_core::prelude::*;
use horizon_core::tokens::TextStep;

/// Web `{ padding: 16 }`.
fn pad() -> Div {
    div().p(px(16.))
}

/// The web `DarkTheme` stories paint their own canvas.
fn canvas_pad(cx: &App) -> Div {
    pad().size_full().bg(cx.theme().color.canvas)
}

/// `text-hz-<step>` in `color`.
fn text(step: TextStep, color: Hsla) -> Div {
    div().text_size(px(step.size)).line_height(px(step.line_height)).text_color(color)
}

/// `font-hz-mono text-hz-<step>` in `color`.
fn mono(step: TextStep, color: Hsla, cx: &App) -> Div {
    text(step, color).font_family(cx.theme().font.mono.clone())
}

/// `hz-caps text-hz-xs text-hz-fg-subtle mb-2`: a pane heading.
fn caps(label: &'static str, cx: &App) -> Div {
    div().mb(px(8.)).child(Text::new(label).caps().tracking(0.12).size(TextSize::Xs).color(cx.theme().color.fg_subtle))
}

// ---------------------------------------------------------------------------------------------------------------
// ScrollArea

const FILES: [&str; 16] = [
    "billing/InvoiceService.kt",
    "billing/RateTable.kt",
    "billing/RateTableTest.kt",
    "billing/TaxRule.kt",
    "billing/Currency.kt",
    "billing/LineItem.kt",
    "billing/Discount.kt",
    "billing/InvoiceRepository.kt",
    "billing/PaymentGateway.kt",
    "billing/Refund.kt",
    "billing/Statement.kt",
    "billing/Ledger.kt",
    "billing/Proration.kt",
    "billing/Subscription.kt",
    "billing/Webhook.kt",
    "billing/Audit.kt",
];

/// Web `FileList`: `p-3`, rows `flex items-center gap-2 py-0.5` of a Kotlin file icon (14) and a mono `sm` path.
fn file_list(cx: &App) -> Div {
    let c = &cx.theme().color;
    let (step, fg_muted) = (cx.theme().text.sm, c.fg_muted);
    div().p(px(12.)).children(FILES.iter().map(|file| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .py(px(2.))
            .child(FileIcon::new(FileKind::Kotlin).size(14.))
            .child(mono(step, fg_muted, cx).child(*file))
    }))
}

/// `ScrollArea className="rounded-hz-field bg-hz-inset" maxHeight={140}` around the file list.
fn file_scroll(cx: &App) -> ScrollArea {
    let theme = cx.theme();
    ScrollArea::new("files").rounded(px(theme.radius.field)).bg(theme.color.inset).max_height(140.).child(file_list(cx))
}

pub const SCROLL_FILE_LIST: Story = Story {
    component: "ScrollArea",
    story: "FileListScroll",
    width: 320.,
    height: 194.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            pad().w(px(320.)).child(file_scroll(cx)).child(
                text(theme.text.xs, theme.color.fg_subtle)
                    .mt(px(8.))
                    .child("16 files · maxHeight 140, scrollbar appears on hover"),
            )
        })
    },
};

pub const SCROLL_LOG_OUTPUT: Story = Story {
    component: "ScrollArea",
    story: "LogOutput",
    width: 320.,
    height: 152.,
    build: |_, _| {
        // `<span fg-subtle>12:04:NN</span> lookup tier N <span success>PASSED</span>`: one run per line, coloured by
        // highlights. Built once.
        let lines: Vec<SharedString> =
            (0..14).map(|i| format!("12:04:{} lookup tier {} PASSED", 10 + i, i + 1).into()).collect();
        element_fn(move |_, cx| {
            let theme = cx.theme();
            let c = &theme.color;
            let (subtle, success) = (c.fg_subtle, c.success);
            let colored = |color: Hsla| HighlightStyle { color: Some(color), ..Default::default() };
            let rows = lines.iter().map(|line| {
                let passed = line.len() - "PASSED".len();
                div().py(px(2.)).child(
                    StyledText::new(line.clone())
                        .with_highlights([(0..8, colored(subtle)), (passed..line.len(), colored(success))]),
                )
            });
            pad().w(px(320.)).child(
                ScrollArea::new("log")
                    .rounded(px(theme.radius.field))
                    .bg(c.panel)
                    .max_height(120.)
                    .child(mono(theme.text.xs, c.fg_muted, cx).p(px(12.)).children(rows)),
            )
        })
    },
};

pub const SCROLL_DARK_THEME: Story = Story {
    component: "ScrollArea",
    story: "DarkTheme",
    width: 320.,
    height: 172.,
    build: |_, _| element_fn(|_, cx| canvas_pad(cx).w(px(320.)).child(file_scroll(cx))),
};

// ---------------------------------------------------------------------------------------------------------------
// SplitPane

/// Web `frame`: 440 x `height`, `rounded-hz-field bg-hz-panel`, clipped, `inset 0 0 0 1px line`.
fn frame(height: f32, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w(px(440.))
        .h(px(height))
        .overflow_hidden()
        .rounded(px(theme.radius.field))
        .bg(theme.color.panel)
        .shadow(vec![BoxShadow::new(px(0.), px(0.), theme.color.line).spread_radius(px(1.)).inset()])
}

/// Web `Explorer`: `p-3 text-hz-sm text-hz-fg-muted`, a caps heading and three files.
fn explorer(cx: &App) -> Div {
    let theme = cx.theme();
    text(theme.text.sm, theme.color.fg_muted)
        .p(px(12.))
        .child(caps("Explorer", cx))
        .child(div().child("InvoiceService.kt"))
        .child(div().child("RateTable.kt"))
        .child(div().child("TaxRule.kt"))
}

/// Web `Editor`: `p-3 font-hz-mono text-hz-sm text-hz-fg`, three lines of Kotlin.
fn editor(cx: &App) -> Div {
    let theme = cx.theme();
    mono(theme.text.sm, theme.color.fg, cx)
        .p(px(12.))
        .child(div().child("class InvoiceService("))
        .child(div().child("\u{a0}\u{a0}private val rates: RateTable,"))
        .child(div().child(")"))
}

pub const SPLIT_HORIZONTAL: Story = Story {
    component: "SplitPane",
    story: "Horizontal",
    width: 472.,
    height: 192.,
    build: |_, _| {
        element_fn(|_, cx| {
            pad().child(
                frame(160., cx).child(
                    SplitPane::new("split")
                        .default_size(150.)
                        .min(80.)
                        .max(260.)
                        .aria_label("Resize explorer")
                        .first(explorer(cx))
                        .second(editor(cx)),
                ),
            )
        })
    },
};

pub const SPLIT_VERTICAL: Story = Story {
    component: "SplitPane",
    story: "Vertical",
    width: 472.,
    height: 232.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let terminal = mono(theme.text.xs, theme.color.fg_muted, cx)
                .p(px(12.))
                .child(div().child("$ ./build test --only RateTableTest"))
                .child(div().child("42 tests passed in 3.1s"));
            pad().child(
                frame(200., cx).child(
                    SplitPane::new("split")
                        .orientation(Orientation::Vertical)
                        .default_size(96.)
                        .min(60.)
                        .aria_label("Resize terminal")
                        .first(editor(cx))
                        .second(terminal),
                ),
            )
        })
    },
};

pub const SPLIT_FIXED_SECOND: Story = Story {
    component: "SplitPane",
    story: "FixedSecond",
    width: 472.,
    height: 192.,
    build: |_, _| {
        element_fn(|_, cx| {
            let theme = cx.theme();
            let apollo = text(theme.text.sm, theme.color.fg_muted)
                .p(px(12.))
                .child(caps("Apollo", cx))
                .child("Extract rate lookup into RateTable.");
            pad().child(
                frame(160., cx).child(
                    SplitPane::new("split")
                        .fixed(SplitSide::Second)
                        .min(100.)
                        .default_size(160.)
                        .aria_label("Resize Apollo panel")
                        .first(editor(cx))
                        .second(apollo),
                ),
            )
        })
    },
};

pub const SPLIT_DARK_THEME: Story = Story {
    component: "SplitPane",
    story: "DarkTheme",
    width: 472.,
    height: 192.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_pad(cx).child(
                frame(160., cx).child(
                    SplitPane::new("split")
                        .default_size(150.)
                        .aria_label("Resize explorer")
                        .first(explorer(cx))
                        .second(editor(cx)),
                ),
            )
        })
    },
};
