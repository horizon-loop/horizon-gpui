//! Demo data of the web AI components (`horizon-ui/src/components/ai/fixtures.ts`) used by the chat
//! stories and gallery sections.

#![allow(dead_code)]

use horizon_chat::prelude::*;
use horizon_core::components::FileKind;

/// Web `DEMO_ANSWER`: a full answer that exercises every Markdown block.
pub const DEMO_ANSWER: &str = "I moved the rate handling in **InvoiceService.kt** onto `RateTable`. `post()` now fails fast when a rate is missing instead of falling back to 1.0.

### What changed

- Removed the inline rate map and the `defaultRate` fallback
- `post()` calls `rateTable.lookup(currency)` and throws `MissingRateException`
- Added a test for the missing-rate path

```kotlin
fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}
```

| File | Change |
|---|---|
| InvoiceService.kt | use RateTable |
| InvoiceServiceTest.kt | missing-rate test |

> A missing rate used to be silent. Check the ledger export before deploying.

Details are in the [rate table notes](https://docs.example.com/billing/rate-table).";

/// Web `DEMO_CODE`: the 14-line snippet a bare CodeBlock shows.
pub const DEMO_CODE: &str = "package com.example.billing

class RateTable(private val source: RateSource) {
    private val cache = HashMap<Currency, Rate>()

    fun lookup(currency: Currency): Rate? {
        cache[currency]?.let { return it }
        val rate = source.fetch(currency) ?: return null
        cache[currency] = rate
        return rate
    }

    fun clear() = cache.clear()
}";

pub const DEMO_SUGGESTIONS: [&str; 4] = [
    "Explain how InvoiceService posts a ledger entry",
    "Add a test for the missing-rate path",
    "Refactor RateTable to cache per currency pair",
    "Find call sites that still use defaultRate",
];

pub fn answer_sources() -> Vec<Source> {
    vec![
        Source::new("1", "RateTable.kt").url("https://docs.example.com/billing/rate-table"),
        Source::new("2", "InvoiceServiceTest.kt").url("https://docs.example.com/billing/invoice-service-test"),
    ]
}

pub const DEMO_FOLLOW_UPS: [&str; 3] = ["Run InvoiceServiceTest", "Show the diff", "Update the other call sites"];

fn steps_done() -> ThoughtTraceData {
    ThoughtTraceData::steps([
        ThoughtStep::new("read", "Reading InvoiceService.kt", ThoughtStatus::Done),
        ThoughtStep::new("find", "Finding RateTable usages", ThoughtStatus::Done),
        ThoughtStep::new("plan", "Planning the edit", ThoughtStatus::Done),
    ])
    .elapsed_ms(8000)
}

/// Web `DEMO_MESSAGES`: a refactor request, then Apollo thinks, reads, edits and answers.
pub fn demo_messages() -> Vec<ChatMessageData> {
    vec![
        ChatMessageData::user("m1", "Refactor InvoiceService to use RateTable and fail fast when a rate is missing.")
            .attachments([Attachment::new("a1", "InvoiceService.kt").kind(FileKind::Kotlin).tokens(1850)])
            .created_at("10:42"),
        ChatMessageData::assistant("m2")
            .model("Apollo Deep")
            .created_at("10:42")
            .thinking(steps_done())
            .tool_calls([
                ToolRunData::new("t1", "read_file", ToolRunStatus::Success).title("Read InvoiceService.kt").duration_ms(120),
                ToolRunData::new("t2", "edit_file", ToolRunStatus::Success).title("Edit InvoiceService.kt").duration_ms(340),
            ])
            .content(DEMO_ANSWER),
    ]
}

/// ChatMessage preview `ANSWER`.
pub fn answer_message() -> ChatMessageData {
    ChatMessageData::assistant("m2")
        .model("Apollo Deep")
        .created_at("10:42")
        .thinking(steps_done())
        .tool_calls([
            ToolRunData::new("t1", "read_file", ToolRunStatus::Success).title("Read InvoiceService.kt").duration_ms(120),
            ToolRunData::new("t2", "edit_file", ToolRunStatus::Success).title("Edit InvoiceService.kt").duration_ms(340),
        ])
        .content("I moved the rate handling in **InvoiceService.kt** onto `RateTable`. `post()` now fails fast when a rate is missing instead of falling back to 1.0.\n\n- Removed the inline rate map and the `defaultRate` fallback\n- `post()` throws `MissingRateException` for an unknown currency\n- Added a test for the missing-rate path")
}

/// ChatMessage preview `USER`.
pub fn user_message() -> ChatMessageData {
    ChatMessageData::user("u1", "Add a test for the missing-rate path in InvoiceService.")
        .created_at("10:42")
        .attachments([
            Attachment::new("a1", "InvoiceServiceTest.kt").kind(FileKind::Kotlin).tokens(920),
            Attachment::new("a2", "RateTable.kt").kind(FileKind::Kotlin).tokens(1850),
        ])
}

pub fn system_message() -> ChatMessageData {
    ChatMessageData::system("s1", "Apollo Balanced joined the session")
}

/// ChatMessage preview `WORKING`.
pub fn working_message() -> ChatMessageData {
    ChatMessageData::assistant("a1")
        .model("Apollo Balanced")
        .created_at("10:43")
        .tool_calls([
            ToolRunData::new("t1", "read_file", ToolRunStatus::Success).title("Read InvoiceServiceTest.kt").duration_ms(110),
            ToolRunData::new("t2", "edit_file", ToolRunStatus::Success).title("Edit InvoiceServiceTest.kt").duration_ms(290),
            ToolRunData::new("t3", "bash", ToolRunStatus::Running).title("./build test --only InvoiceServiceTest"),
        ])
        .content("I added `missing rate throws MissingRateException` next to the other `post()` tests. It builds an invoice in a currency the rate table does not know and asserts the typed error. Running it now to")
        .streaming(true)
}

/// ChatMessage preview `FAILED`.
pub fn failed_message() -> ChatMessageData {
    ChatMessageData::assistant("a2")
        .model("Apollo Balanced")
        .created_at("10:44")
        .error("The model service did not respond. Nothing was changed.")
}

/// ChatThread preview `LIVE`.
pub fn live_messages() -> Vec<ChatMessageData> {
    vec![
        ChatMessageData::user("u1", "Add a test for the missing-rate path in InvoiceService.")
            .attachments([Attachment::new("a1", "InvoiceServiceTest.kt").kind(FileKind::Kotlin).tokens(920)])
            .created_at("10:42"),
        system_message(),
        ChatMessageData::assistant("a1")
            .model("Apollo Balanced")
            .created_at("10:42")
            .tool_calls([
                ToolRunData::new("t1", "read_file", ToolRunStatus::Success).title("Read InvoiceServiceTest.kt").duration_ms(110),
                ToolRunData::new("t2", "edit_file", ToolRunStatus::Success).title("Edit InvoiceServiceTest.kt").duration_ms(290),
            ])
            .content("I added `missing rate throws MissingRateException` next to the other `post()` tests. It builds an invoice in a currency the rate table does not know and asserts the typed error."),
        ChatMessageData::user("u2", "Also cover the zero-amount case."),
        ChatMessageData::assistant("a2").model("Apollo Balanced").error("The model service did not respond. Nothing was changed."),
    ]
}

// --- the long conversation (perf) --------------------------------------------------------------------------------

const PROMPTS: [&str; 6] = [
    "Why does `post()` still fall back to 1.0 for unknown currencies?",
    "Add a test for the zero-amount invoice.",
    "Show me every call site of `defaultRate`.",
    "Can RateTable cache per currency pair instead?",
    "Summarise what changed in the ledger export.",
    "Rename MissingRateException to UnknownRateException everywhere.",
];

const ANSWERS: [&str; 5] = [
    "The fallback lives in `InvoiceService.post()`: when `rates[currency]` is missing it uses **defaultRate**, which is 1.0. That is how the March ledger drifted.\n\n- `post()` reads the inline map first\n- `defaultRate` is only set in `BillingModule`\n- No test covers the missing case",
    "Added `zero amount posts an empty receipt` next to the other posting tests.\n\n```kotlin\n@Test fun `zero amount posts an empty receipt`() {\n    val receipt = service.post(invoice(amount = 0))\n    assertEquals(Money.ZERO, receipt.total)\n}\n```\n\nIt passes on the first run.",
    "Three call sites still use it:\n\n| File | Line | Use |\n|---|---|---|\n| InvoiceService.kt | 41 | fallback rate |\n| BillingModule.kt | 18 | binding |\n| LedgerExport.kt | 77 | export default |\n\nThe export one is the risky one.",
    "Yes. `RateTable` can key its cache by `CurrencyPair` instead of `Currency`:\n\n1. Introduce `CurrencyPair(from, to)`\n2. Change `cache` to `HashMap<CurrencyPair, Rate>`\n3. Update `lookup` to take the pair\n\n> The export job converts twice per row, so this halves its lookups.",
    "The export now writes the resolved rate per row instead of the default. Rows with a missing rate fail the job with a typed error, so a drift can no longer pass silently. See the [export notes](https://docs.example.com/billing/export).",
];

/// `n` messages alternating user prompts and varied assistant answers (paragraphs, lists, code, tables, quotes),
/// some with thinking traces and tool calls.
pub fn long_thread(n: usize) -> Vec<ChatMessageData> {
    (0..n)
        .map(|i| {
            if i % 2 == 0 {
                ChatMessageData::user(format!("u{i}"), PROMPTS[(i / 2) % PROMPTS.len()]).created_at(format!("{:02}:{:02}", 9 + i / 120, (i / 2) % 60))
            } else {
                let k = (i / 2) % ANSWERS.len();
                let mut msg = ChatMessageData::assistant(format!("a{i}"))
                    .model(if k.is_multiple_of(2) { "Apollo Deep" } else { "Apollo Balanced" })
                    .content(ANSWERS[k]);
                if k == 1 {
                    msg = msg.thinking(steps_done()).tool_calls([
                        ToolRunData::new(format!("t{i}a"), "read_file", ToolRunStatus::Success).title("Read InvoiceServiceTest.kt").duration_ms(110),
                        ToolRunData::new(format!("t{i}b"), "edit_file", ToolRunStatus::Success).title("Edit InvoiceServiceTest.kt").duration_ms(290),
                    ]);
                }
                msg
            }
        })
        .collect()
}
