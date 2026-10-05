//! Web preview stories `ChatMessage/*`, `ChatThread/*`, `CodeBlock/*`, `Markdown/*`, `StreamedAnswer/*`.
//!
//! The web story box shrinks to its content (`fidelity/web/main.tsx`), so every story lays out shrink-to-fit inside
//! the web `box` (`padding: 16`, a `maxWidth`). Tool calls render through `horizon-agents`' ToolRunGroup when the
//! `agents` feature is on (fidelity: `KS_FEATURES=chat,agents`); without it they take no space.

use super::fixtures::*;
use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, ParentElement, Styled, div, px};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;
use horizon_text::Language;

/// Story windows show the settled frame (the web previews render with reduced motion where it matters).
fn settled(cx: &mut App) {
    cx.global_mut::<Theme>().reduced_motion = true;
    #[cfg(feature = "agents")]
    horizon_agents::init(cx);
}

/// Web `box`: `padding: 16; maxWidth: w` (shrink-to-fit).
fn boxed(max_w: f32) -> Div {
    div().flex().flex_col().items_start().p(px(16.)).max_w(px(max_w))
}

/// Web ChatMessage `box`: a 640px column with `gap: 16`.
fn message_box(max_w: f32) -> Div {
    div().flex().flex_col().gap(px(16.)).p(px(16.)).w(px(max_w))
}

fn canvas_bg(el: Div, cx: &App) -> Div {
    el.bg(cx.theme().color.canvas)
}

// --- ChatMessage ---------------------------------------------------------------------------------------------------

pub const MESSAGE_ASSISTANT_ANSWER: Story = Story {
    component: "ChatMessage",
    story: "AssistantAnswer",
    width: 640.,
    height: 372.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| message_box(640.).child(ChatMessage::new(answer_message())))
    },
};

pub const MESSAGE_USER_TURN: Story = Story {
    component: "ChatMessage",
    story: "UserTurn",
    width: 416.,
    height: 212.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| {
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .p(px(16.))
                .w(px(416.))
                .child(ChatMessage::new(user_message()))
                .child(ChatMessage::new(system_message()))
        })
    },
};

pub const MESSAGE_STREAMING: Story = Story {
    component: "ChatMessage",
    story: "Streaming",
    width: 640.,
    height: 289.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| message_box(640.).child(ChatMessage::new(working_message())))
    },
};

pub const MESSAGE_ERROR_WITH_RETRY: Story = Story {
    component: "ChatMessage",
    story: "ErrorWithRetry",
    width: 560.,
    height: 134.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| message_box(560.).child(ChatMessage::new(failed_message()).on_retry(|_, _| {})))
    },
};

pub const MESSAGE_DARK_THEME: Story = Story {
    component: "ChatMessage",
    story: "DarkTheme",
    width: 640.,
    height: 395.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            canvas_bg(div().p(px(16.)).w(px(640.)), cx).child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .max_w(px(608.))
                    .child(ChatMessage::new(user_message()))
                    .child(ChatMessage::new(working_message())),
            )
        })
    },
};

// --- ChatThread ----------------------------------------------------------------------------------------------------

/// Web `rounded-hz-card bg-hz-surface shadow-hz-1` frame of `height`, inside `padding: 16`.
fn thread_frame(thread: gpui::Entity<ChatThread>, height: f32, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .h(px(height))
        .flex()
        .flex_col()
        .rounded(px(theme.radius.card))
        .bg(theme.color.surface)
        .shadow(theme.depth.elevation[1].box_shadows())
        .overflow_hidden()
        .child(thread)
}

pub const THREAD_CONVERSATION: Story = Story {
    component: "ChatThread",
    story: "Conversation",
    width: 800.,
    height: 652.,
    build: |_, cx| {
        #[cfg(feature = "agents")]
        horizon_agents::init(cx);
        let thread = cx.new(|cx| ChatThread::new("conversation", cx).auto_scroll(false).messages(demo_messages(), cx));
        element_fn(move |_, cx| div().p(px(16.)).w(px(800.)).child(thread_frame(thread.clone(), 620., cx)))
    },
};

pub const THREAD_ERROR_AND_TYPING: Story = Story {
    component: "ChatThread",
    story: "ErrorAndTyping",
    width: 800.,
    height: 672.,
    build: |_, cx| {
        settled(cx);
        let thread = cx.new(|cx| {
            ChatThread::new("error-typing", cx).on_retry(|_, _, _| {}).messages(live_messages(), cx).typing(true, cx)
        });
        element_fn(move |_, cx| div().p(px(16.)).w(px(800.)).child(thread_frame(thread.clone(), 640., cx)))
    },
};

pub const THREAD_EMPTY_STATE: Story = Story {
    component: "ChatThread",
    story: "EmptyState",
    width: 688.,
    height: 372.,
    build: |_, cx| {
        let thread = cx.new(|cx| {
            ChatThread::new("empty", cx)
                .suggestions([
                    "Explain how InvoiceService posts a ledger entry",
                    "Add a test for the missing-rate path",
                    "Find call sites that still use defaultRate",
                ])
                .on_suggestion(|_, _, _| {})
        });
        element_fn(move |_, cx| div().p(px(16.)).w(px(688.)).child(thread_frame(thread.clone(), 340., cx)))
    },
};

pub const THREAD_DARK_THEME: Story = Story {
    component: "ChatThread",
    story: "DarkTheme",
    width: 800.,
    height: 668.,
    build: |_, cx| {
        #[cfg(feature = "agents")]
        horizon_agents::init(cx);
        let thread = cx.new(|cx| ChatThread::new("conversation-dark", cx).auto_scroll(false).messages(demo_messages(), cx));
        element_fn(move |_, cx| {
            canvas_bg(div().p(px(16.)).pb(px(32.)).w(px(800.)), cx).child(thread_frame(thread.clone(), 620., cx))
        })
    },
};

/// The extra under a message in `ChatThread/WithExtras`: a designer comment card with a live status.
struct CommentCardView {
    id: &'static str,
    target: &'static str,
    text: &'static str,
    status: (&'static str, Tone),
}

impl gpui::Render for CommentCardView {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        let theme = cx.theme();
        let (c, sm) = (&theme.color, theme.text.sm);
        Card::new(self.id).padding(CardPadding::Sm).w(px(320.)).child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().font_weight(gpui::FontWeight::SEMIBOLD).text_color(c.fg).child(self.id))
                        .child(Badge::new(self.status.0).tone(self.status.1))
                        .child(div().text_color(c.fg_muted).child(self.target)),
                )
                .child(div().text_color(c.fg).child(self.text)),
        )
    }
}

pub const THREAD_WITH_EXTRAS: Story = Story {
    component: "ChatThread",
    story: "WithExtras",
    width: 800.,
    height: 560.,
    build: |_, cx| {
        settled(cx);
        let messages = [
            ChatMessageData::user("u1", "Two notes on the cockpit."),
            ChatMessageData::user("c1", "C1 · Gate row"),
            ChatMessageData::user("c2", "C2 · Deploy badge"),
            ChatMessageData::assistant("a1").content("Tightened the gate rows to 32px and moved the badge to the **warning** tone."),
        ];
        let thread = cx.new(|cx| {
            ChatThread::new("with-extras", cx).auto_scroll(false).messages(messages, cx).message_extra(
                |msg, cx| {
                    let card = match msg.id.as_ref() {
                        "c1" => CommentCardView {
                            id: "C1",
                            target: "cockpit · Gate row",
                            text: "Rows feel loose; make them denser.",
                            status: ("done", Tone::Success),
                        },
                        "c2" => CommentCardView {
                            id: "C2",
                            target: "cockpit · Deploy badge",
                            text: "Wrong tone for a pending deploy.",
                            status: ("working", Tone::Ai),
                        },
                        _ => return None,
                    };
                    Some(cx.new(|_| card).into())
                },
                cx,
            )
        });
        element_fn(move |_, cx| div().p(px(16.)).w(px(800.)).child(thread_frame(thread.clone(), 528., cx)))
    },
};

// --- CodeBlock -----------------------------------------------------------------------------------------------------

const SNIPPET: &str = "fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}";
const PATCH: &str = "@@ -41,3 +41,4 @@ fun post\n-    val rate = rates[invoice.currency] ?: defaultRate\n+    val rate = rateTable.lookup(invoice.currency)\n+        ?: throw MissingRateException(invoice.currency)\n     val amount = invoice.total.convert(rate)";

fn log_text() -> String {
    (1..=18).map(|i| format!("[{i:02}] billing.InvoiceServiceTest > case {i} ........ ok")).collect::<Vec<_>>().join("\n")
}

pub const CODE_DEFAULT: Story = Story {
    component: "CodeBlock",
    story: "Default",
    width: 460.,
    height: 364.,
    build: |_, _| {
        element_fn(|_, _| {
            boxed(620.).child(CodeBlock::new("default", DEMO_CODE).language(Language::Kotlin).filename("RateTable.kt"))
        })
    },
};

pub const CODE_APPLY_AND_INSERT: Story = Story {
    component: "CodeBlock",
    story: "ApplyAndInsert",
    width: 477.,
    height: 184.,
    build: |_, _| {
        element_fn(|_, _| {
            boxed(620.).child(
                CodeBlock::new("apply", SNIPPET)
                    .language(Language::Kotlin)
                    .filename("InvoiceService.kt")
                    .show_line_numbers(true)
                    .on_apply(|_, _, _| {})
                    .on_insert(|_, _, _| {}),
            )
        })
    },
};

pub const CODE_APPLIED: Story = Story {
    component: "CodeBlock",
    story: "Applied",
    width: 453.,
    height: 184.,
    build: |_, _| {
        element_fn(|_, _| {
            boxed(620.).child(
                CodeBlock::new("applied", SNIPPET)
                    .language(Language::Kotlin)
                    .filename("InvoiceService.kt")
                    .on_apply(|_, _, _| {})
                    .applied(true),
            )
        })
    },
};

pub const CODE_DIFF: Story = Story {
    component: "CodeBlock",
    story: "Diff",
    width: 484.,
    height: 184.,
    build: |_, _| {
        element_fn(|_, _| {
            boxed(620.).child(
                CodeBlock::new("diff", PATCH)
                    .language(Language::Diff)
                    .variant(CodeVariant::Diff)
                    .filename("InvoiceService.kt")
                    .show_line_numbers(true),
            )
        })
    },
};

pub const CODE_SCROLL_AND_WRAP: Story = Story {
    component: "CodeBlock",
    story: "ScrollAndWrap",
    width: 620.,
    height: 288.,
    build: |_, _| {
        let log = log_text();
        element_fn(move |_, _| {
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(16.))
                .w(px(620.))
                .child(CodeBlock::new("log", log.clone()).language(Language::Plain).max_height(px(120.)))
                .child(
                    CodeBlock::new(
                        "wrap",
                        "./build test --only InvoiceServiceTest --retries 2 --report-dir build/reports/tests --fail-fast --parallel",
                    )
                    .language(Language::Bash)
                    .wrap(true),
                )
        })
    },
};

pub const CODE_DARK_THEME: Story = Story {
    component: "CodeBlock",
    story: "DarkTheme",
    width: 477.,
    height: 184.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas_bg(div().flex().flex_col().items_start().p(px(16.)), cx).child(
                div().max_w(px(588.)).child(
                    CodeBlock::new("dark", SNIPPET)
                        .language(Language::Kotlin)
                        .filename("InvoiceService.kt")
                        .show_line_numbers(true)
                        .on_apply(|_, _, _| {})
                        .on_insert(|_, _, _| {}),
                ),
            )
        })
    },
};

// --- Markdown ------------------------------------------------------------------------------------------------------

const MD_ANSWER: &str = "### Rate lookup moved

I moved the rate handling in **InvoiceService.kt** onto `RateTable`, so a missing currency now fails fast instead of defaulting to *zero*.

- `RateTable.lookup` returns the rate or throws `MissingRateException`
- `InvoiceService.post` no longer keeps its own fallback
- Two tests cover the missing-rate path

> The ledger is untouched until the billing tests pass.";

pub const MARKDOWN_ANSWER: Story = Story {
    component: "Markdown",
    story: "Answer",
    width: 560.,
    height: 216.,
    build: |_, _| element_fn(|_, _| boxed(560.).child(Markdown::new("answer", MD_ANSWER))),
};

pub const MARKDOWN_CODE_AND_STEPS: Story = Story {
    component: "Markdown",
    story: "CodeAndSteps",
    width: 366.,
    height: 204.,
    build: |_, _| {
        element_fn(|_, _| {
            boxed(560.).child(Markdown::new(
                "steps",
                "1. Extract the rate lookup\n2. Delete the fallback\n3. Run the billing tests\n\n```kotlin\nval rate = rates.lookup(currency)\n    ?: throw MissingRateException(currency)\n```",
            ))
        })
    },
};

pub const MARKDOWN_TABLE: Story = Story {
    component: "Markdown",
    story: "Table",
    width: 310.,
    height: 184.,
    build: |_, _| {
        element_fn(|_, _| {
            boxed(560.).child(Markdown::new(
                "table",
                "| File | Added | Removed |\n| --- | --- | --- |\n| InvoiceService.kt | 12 | 18 |\n| RateTable.kt | 9 | 2 |\n| RateTableTest.kt | 31 | 0 |\n\nSee the [billing guide](https://example.com/billing) for the rollout plan.",
            ))
        })
    },
};

pub const MARKDOWN_DARK_THEME: Story = Story {
    component: "Markdown",
    story: "DarkTheme",
    width: 560.,
    height: 216.,
    build: |_, _| element_fn(|_, cx| canvas_bg(boxed(560.), cx).child(Markdown::new("answer-dark", MD_ANSWER))),
};

// --- StreamedAnswer ------------------------------------------------------------------------------------------------

const SA_ANSWER: &str = "I moved the rate handling in **InvoiceService.kt** onto `RateTable`. `post()` now fails fast when a rate is missing instead of falling back to 1.0.

### What changed

- Removed the inline rate map and the `defaultRate` fallback
- `post()` calls `rateTable.lookup(currency)` and throws `MissingRateException`
- Added a test for the missing-rate path

```kotlin
val rate = rateTable.lookup(invoice.currency)
    ?: throw MissingRateException(invoice.currency)
```";

pub const ANSWER_COMPLETED: Story = Story {
    component: "StreamedAnswer",
    story: "Completed",
    width: 600.,
    height: 362.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| {
            div().p(px(16.)).w(px(600.)).child(
                StreamedAnswer::new("completed", SA_ANSWER)
                    .sources(answer_sources())
                    .follow_ups(DEMO_FOLLOW_UPS)
                    .on_follow_up(|_, _, _| {}),
            )
        })
    },
};

pub const ANSWER_SHORT_WITH_CITATIONS: Story = Story {
    component: "StreamedAnswer",
    story: "ShortWithCitations",
    width: 600.,
    height: 128.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| {
            div().p(px(16.)).w(px(600.)).child(
                StreamedAnswer::new(
                    "short",
                    "The ledger drift came from the `defaultRate` fallback: any invoice in a currency without a published rate was posted at **1.0**. Since the change, `post()` throws `MissingRateException` instead [1]. Both posting tests pass [2].",
                )
                .sources(answer_sources()),
            )
        })
    },
};

pub const ANSWER_FOLLOW_UPS_ONLY: Story = Story {
    component: "StreamedAnswer",
    story: "FollowUpsOnly",
    width: 600.,
    height: 110.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, _| {
            div().p(px(16.)).w(px(600.)).child(
                StreamedAnswer::new(
                    "follow-ups",
                    "All 14 billing tests pass on rate-table-refactor. Want me to open the pull request or check the export job first?",
                )
                .follow_ups(["Open the pull request", "Check the export job"])
                .on_follow_up(|_, _, _| {}),
            )
        })
    },
};

pub const ANSWER_DARK_THEME: Story = Story {
    component: "StreamedAnswer",
    story: "DarkTheme",
    width: 600.,
    height: 362.,
    build: |_, cx| {
        settled(cx);
        element_fn(|_, cx| {
            canvas_bg(div().p(px(16.)).w(px(600.)), cx).child(
                div().max_w(px(568.)).child(
                    StreamedAnswer::new("completed-dark", SA_ANSWER).sources(answer_sources()).follow_ups(DEMO_FOLLOW_UPS),
                ),
            )
        })
    },
};
