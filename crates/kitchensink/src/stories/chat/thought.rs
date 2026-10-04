//! Web preview stories `ThoughtTrace/*`, `SelectionToolbar/*` and `InlineSuggestion/*`
//! (`horizon-ui/.design-sync/previews/{ThoughtTrace,SelectionToolbar,InlineSuggestion}.tsx`). The web
//! renders them with reduced motion; the native traces start at the same resting frame.

use crate::registry::{Story, element_fn};
use gpui::{Div, ParentElement, Styled, div, px};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;
use horizon_text::{HighlightedLine, Language, highlight};

// --- ThoughtTrace ---

/// Web `box`: `padding: 16; max-width: 560`.
fn trace_box() -> Div {
    div().flex().flex_col().p(px(16.)).max_w(px(560.))
}

fn steps_done() -> Vec<ThoughtStep> {
    vec![
        ThoughtStep::new("read", "Reading InvoiceService.kt", ThoughtStatus::Done).detail("214 lines, one hard-coded rate map"),
        ThoughtStep::new("find", "Finding RateTable usages", ThoughtStatus::Done).detail("3 call sites in billing/"),
        ThoughtStep::new("plan", "Planning the edit", ThoughtStatus::Done).detail("Replace the rate map with RateTable.lookup"),
    ]
}

fn steps_live() -> Vec<ThoughtStep> {
    vec![
        ThoughtStep::new("read", "Reading InvoiceService.kt", ThoughtStatus::Done).detail("214 lines, one hard-coded rate map"),
        ThoughtStep::new("find", "Finding RateTable usages", ThoughtStatus::Done).detail("3 call sites in billing/"),
        ThoughtStep::new("plan", "Planning the edit", ThoughtStatus::Active).detail("Replace the rate map with RateTable.lookup"),
        ThoughtStep::new("tests", "Choosing tests to run", ThoughtStatus::Pending),
    ]
}

const REASONING: &str = "InvoiceService.post() builds the rate map inline on every call. RateTable already caches lookups per currency pair, so the map can go. A missing rate should fail fast with a typed error instead of falling back to 1.0, which is what let the March ledger drift.";

fn sources() -> Vec<Source> {
    vec![
        Source::new("1", "RateTable.kt").url("https://docs.example.com/billing/rate-table"),
        Source::new("2", "Ledger drift postmortem").url("https://docs.example.com/postmortems/ledger-drift"),
        Source::new("3", "Currency rounding rules"),
        Source::new("4", "InvoiceServiceTest.kt").url("https://docs.example.com/billing/invoice-service-test"),
    ]
}

const CODE: &str = "fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}";

pub const TRACE_STEPS_IN_PROGRESS: Story = Story {
    component: "ThoughtTrace",
    story: "StepsInProgress",
    width: 327.,
    height: 218.,
    build: |_, _| element_fn(|_, _| trace_box().child(ThoughtTrace::new("trace", ThoughtTraceData::steps(steps_live())))),
};

pub const TRACE_STEPS_SETTLED: Story = Story {
    component: "ThoughtTrace",
    story: "StepsSettled",
    width: 327.,
    height: 230.,
    build: |_, _| {
        element_fn(|_, _| {
            let data = ThoughtTraceData::steps(steps_done()).elapsed_ms(8000);
            trace_box().child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(ThoughtTrace::new("open", data.clone()))
                    .child(ThoughtTrace::new("closed", data).default_collapsed(true)),
            )
        })
    },
};

pub const TRACE_REASONING: Story = Story {
    component: "ThoughtTrace",
    story: "Reasoning",
    width: 560.,
    height: 148.,
    build: |_, _| {
        element_fn(|_, _| trace_box().child(ThoughtTrace::new("trace", ThoughtTraceData::reasoning(REASONING).elapsed_ms(12000))))
    },
};

pub const TRACE_SEARCH: Story = Story {
    component: "ThoughtTrace",
    story: "Search",
    width: 560.,
    height: 146.,
    build: |_, _| element_fn(|_, _| trace_box().child(ThoughtTrace::new("trace", ThoughtTraceData::search(sources()).elapsed_ms(5000)))),
};

pub const TRACE_CODING: Story = Story {
    component: "ThoughtTrace",
    story: "Coding",
    width: 459.,
    height: 184.,
    build: |_, _| element_fn(|_, _| trace_box().child(ThoughtTrace::new("trace", ThoughtTraceData::coding(CODE).elapsed_ms(3000)))),
};

pub const TRACE_DARK_THEME: Story = Story {
    component: "ThoughtTrace",
    story: "DarkTheme",
    width: 327.,
    height: 218.,
    build: |_, _| {
        element_fn(|_, cx| {
            div()
                .flex()
                .flex_col()
                .p(px(16.))
                .size_full()
                .bg(cx.theme().color.canvas)
                .child(div().flex().flex_col().max_w(px(528.)).child(ThoughtTrace::new("trace", ThoughtTraceData::steps(steps_live()))))
        })
    },
};

// --- SelectionToolbar ---

/// Web `center`: `display: flex; justify-content: center; padding: 24px 16px`.
fn center() -> Div {
    div().flex().justify_center().items_start().px(px(16.)).py(px(24.))
}

/// The web demo actions (`DEFAULT_ACTIONS`).
fn default_actions() -> Vec<SelectionToolbarAction> {
    vec![
        SelectionToolbarAction::new("ask", "Ask").ai(true),
        SelectionToolbarAction::new("explain", "Explain").ai(true),
        SelectionToolbarAction::new("refactor", "Refactor").ai(true),
        SelectionToolbarAction::new("add-to-chat", "Add to chat"),
        SelectionToolbarAction::new("copy", "Copy"),
    ]
}

pub const TOOLBAR_ABOVE: Story = Story {
    component: "SelectionToolbar",
    story: "Above",
    width: 584.,
    height: 122.,
    build: |_, _| {
        element_fn(|_, _| {
            center().child(SelectionToolbar::new("selection", "rates.lookup(currency)").actions(default_actions()).on_action(|_, _, _, _| {}))
        })
    },
};

pub const TOOLBAR_BELOW_WITH_SHORTCUTS: Story = Story {
    component: "SelectionToolbar",
    story: "BelowWithShortcuts",
    width: 477.,
    height: 122.,
    build: |_, _| {
        element_fn(|_, _| {
            center().child(
                SelectionToolbar::new("selection", "rates.lookup(currency)")
                    .anchor(SelectionToolbarAnchor::Below)
                    .actions([
                        SelectionToolbarAction::new("ask", "Ask").ai(true).shortcut("⌘L"),
                        SelectionToolbarAction::new("explain", "Explain").ai(true),
                        SelectionToolbarAction::new("copy", "Copy").shortcut("⌘C"),
                    ]),
            )
        })
    },
};

pub const TOOLBAR_PLAIN_ACTIONS: Story = Story {
    component: "SelectionToolbar",
    story: "PlainActions",
    width: 494.,
    height: 122.,
    build: |_, _| {
        element_fn(|_, _| {
            center().child(SelectionToolbar::new("selection", "MissingRateException").actions([
                SelectionToolbarAction::new("rename", "Rename").shortcut("F2"),
                SelectionToolbarAction::new("find", "Find references"),
                SelectionToolbarAction::new("copy", "Copy").shortcut("⌘C"),
            ]))
        })
    },
};

pub const TOOLBAR_DARK_THEME: Story = Story {
    component: "SelectionToolbar",
    story: "DarkTheme",
    width: 584.,
    height: 138.,
    build: |_, _| {
        element_fn(|_, cx| {
            center()
                .pb(px(40.))
                .size_full()
                .bg(cx.theme().color.canvas)
                .child(SelectionToolbar::new("selection", "rates.lookup(currency)").actions(default_actions()))
        })
    },
};

// --- InlineSuggestion ---

/// Web `box`: `padding: 16; max-width: 620`.
fn suggestion_box() -> Div {
    div().flex().flex_col().p(px(16.)).max_w(px(620.))
}

fn kotlin(lines: &[&str]) -> Vec<HighlightedLine> {
    lines.iter().map(|line| highlight(line, Language::Kotlin).remove(0)).collect()
}

/// The web demo (`DEMO_INLINE_BEFORE` / `DEMO_INLINE_SUGGESTION`).
fn demo_before() -> Vec<HighlightedLine> {
    kotlin(&[
        "    fun post(invoice: Invoice): Receipt {",
        "        val rate = rateTable.lookup(invoice.currency)",
        "            ?: throw MissingRateException(invoice.currency)",
    ])
}

fn demo_suggestion() -> Vec<HighlightedLine> {
    kotlin(&[
        "        val amount = invoice.total.convert(rate)",
        "        ledger.record(invoice, amount)",
        "        return Receipt(invoice.id, amount)",
        "    }",
    ])
}

fn refund_before() -> Vec<HighlightedLine> {
    kotlin(&[
        "    fun refund(receipt: Receipt): Receipt {",
        "        val entry = ledger.find(receipt.id)",
        "            ?: throw MissingEntryException(receipt.id)",
    ])
}

fn refund_suggestion() -> Vec<HighlightedLine> {
    kotlin(&["        val reversal = ledger.reverse(entry)", "        return Receipt(receipt.id, reversal.amount)", "    }"])
}

pub const SUGGESTION_PENDING: Story = Story {
    component: "InlineSuggestion",
    story: "Pending",
    width: 549.,
    height: 211.,
    build: |_, _| {
        element_fn(|_, _| {
            suggestion_box().child(
                InlineSuggestion::new("suggestion")
                    .before(demo_before())
                    .suggestion(demo_suggestion())
                    .total(3)
                    .on_accept(|_, _| {})
                    .on_reject(|_, _| {})
                    .on_next(|_, _| {}),
            )
        })
    },
};

pub const SUGGESTION_SINGLE: Story = Story {
    component: "InlineSuggestion",
    story: "SingleSuggestion",
    width: 510.,
    height: 190.,
    build: |_, _| {
        element_fn(|_, _| {
            suggestion_box().child(
                InlineSuggestion::new("suggestion")
                    .before(refund_before())
                    .suggestion(refund_suggestion())
                    .total(1)
                    .on_accept(|_, _| {})
                    .on_reject(|_, _| {}),
            )
        })
    },
};

pub const SUGGESTION_SECOND_OF_THREE: Story = Story {
    component: "InlineSuggestion",
    story: "SecondOfThree",
    width: 510.,
    height: 190.,
    build: |_, _| {
        element_fn(|_, _| {
            suggestion_box().child(
                InlineSuggestion::new("suggestion")
                    .before(refund_before())
                    .suggestion(refund_suggestion())
                    .index(2)
                    .total(3)
                    .on_accept(|_, _| {})
                    .on_reject(|_, _| {})
                    .on_next(|_, _| {}),
            )
        })
    },
};

pub const SUGGESTION_DARK_THEME: Story = Story {
    component: "InlineSuggestion",
    story: "DarkTheme",
    width: 549.,
    height: 227.,
    build: |_, _| {
        element_fn(|_, cx| {
            div().flex().flex_col().p(px(16.)).pb(px(32.)).size_full().bg(cx.theme().color.canvas).child(
                div().flex().flex_col().max_w(px(588.)).child(
                    InlineSuggestion::new("suggestion")
                        .before(demo_before())
                        .suggestion(demo_suggestion())
                        .total(3)
                        .on_accept(|_, _| {})
                        .on_reject(|_, _| {})
                        .on_next(|_, _| {}),
                ),
            )
        })
    },
};
