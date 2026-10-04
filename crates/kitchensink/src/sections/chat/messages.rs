//! Gallery sections of the chat slice's message components:
//!
//! - `chat` (Messages & answers): ChatMessage in every role and state, CodeBlock variants, Markdown, StreamedAnswer
//!   (its simulated reveal behind Play, so the page idles at 0 frames).
//! - `chat-thread` (Long thread): a 500-message ChatThread filling the page, plus "Stream a reply": an answer
//!   streaming in at 60 tokens/s at the bottom (follow-tail; scroll up to stop following, "Jump to latest" to
//!   resume). `KS_CHAT_STREAM=1` starts streaming when the page opens (for `measure chat-thread`).
//! - `markdown` (Long markdown): a long answer with tables and code, one page row per block.

#[path = "../../stories/chat/fixtures.rs"]
mod fixtures;

use crate::registry::Page;
use fixtures::*;
use gpui::{
    App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Task, Window, div,
    px,
};
use horizon_chat::prelude::*;
use horizon_core::prelude::*;
use horizon_text::Language;
use std::sync::Arc;
use std::time::Duration;

fn pair() -> Div {
    div().flex().items_start().gap(px(24.))
}

/// The tool-calls renderer (agents' ToolRunGroup) when that crate is compiled in.
fn install_tool_calls(cx: &mut App) {
    #[cfg(feature = "agents")]
    horizon_agents::init(cx);
    #[cfg(not(feature = "agents"))]
    let _ = cx;
}

// --- chat ----------------------------------------------------------------------------------------------------------

/// The page's animation switch: live parts of the streaming turn (running tool spinner, shimmer) run only while on.
struct Motion {
    playing: bool,
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        Button::new("chat-motion", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                cx.notify();
            }))
    }
}

/// Restarts the StreamedAnswer reveal: Play bumps the generation, which keys a fresh answer.
struct Reveal {
    playing: bool,
    generation: u32,
}

impl Render for Reveal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        let generation = self.generation;
        let toggle = Button::new("reveal-play", if playing { "Show finished" } else { "Play reveal" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                this.generation += 1;
                cx.notify();
            }));
        div().flex().flex_col().gap(px(12.)).w(px(600.)).child(div().flex().child(toggle)).child(
            StreamedAnswer::new(SharedString::from(format!("reveal-{generation}")), DEMO_ANSWER)
                .simulate(playing)
                .sources(answer_sources())
                .follow_ups(DEMO_FOLLOW_UPS)
                .on_done({
                    let this = cx.entity().downgrade();
                    move |_, cx| {
                        this.update(cx, |this, cx| {
                            this.playing = false;
                            cx.notify();
                        })
                        .ok();
                    }
                }),
        )
    }
}

pub fn chat(page: &mut Page, _window: &mut Window, cx: &mut App) {
    install_tool_calls(cx);
    let motion = cx.new(|_| Motion { playing: false });
    page.note(
        "Chat turns, code blocks and markdown answers. Hover an answer to show its actions. Nothing animates at rest; \
         the reveal runs only after Play.",
    );
    let m = motion.clone();
    page.row(move |_, _| m.clone());
    page.heading("ChatMessage", Some("User turn with attachments, system pill, an answer, a streaming turn, an error."));
    page.row(|_, _| {
        pair()
            .child(div().w(px(420.)).child(ChatMessage::new(user_message()).animated(false)))
            .child(div().w(px(420.)).flex().flex_col().gap(px(16.)).child(ChatMessage::new(system_message())).child(
                ChatMessage::new(failed_message()).animated(false).on_retry(|_, _| {}),
            ))
    });
    page.row(|_, _| div().w(px(640.)).child(ChatMessage::new(answer_message()).animated(false).on_retry(|_, _| {})));
    let m = motion.clone();
    page.row(move |_, cx| {
        let playing = m.read(cx).playing;
        div().w(px(640.)).child(ChatMessage::new(working_message()).animated(playing))
    });

    page.heading("CodeBlock", Some("Header with file, language, Copy / Insert / Apply; line numbers, diff, scroll, wrap."));
    page.row(|_, _| {
        pair()
            .child(
                CodeBlock::new("g-apply", SNIPPET)
                    .language(Language::Kotlin)
                    .filename("InvoiceService.kt")
                    .show_line_numbers(true)
                    .on_apply(|_, _, _| {})
                    .on_insert(|_, _, _| {}),
            )
            .child(
                CodeBlock::new("g-applied", SNIPPET)
                    .language(Language::Kotlin)
                    .filename("InvoiceService.kt")
                    .on_apply(|_, _, _| {})
                    .applied(true),
            )
    });
    page.row(|_, _| {
        pair()
            .child(
                CodeBlock::new("g-diff", PATCH)
                    .variant(CodeVariant::Diff)
                    .filename("InvoiceService.kt")
                    .show_line_numbers(true),
            )
            .child(div().w(px(420.)).child(CodeBlock::new("g-log", LOG.join("\n")).max_height(px(120.))))
    });
    page.row(|_, _| CodeBlock::new("g-default", DEMO_CODE).language(Language::Kotlin).filename("RateTable.kt").w(px(520.)));

    page.heading("Markdown", Some("Headings, lists, code, tables, quotes, safe links."));
    page.row(|_, _| div().w(px(640.)).child(Markdown::new("g-md", DEMO_ANSWER)));

    page.heading("StreamedAnswer", Some("Citations and follow-ups appear once the text is complete."));
    let reveal = cx.new(|_| Reveal { playing: false, generation: 0 });
    page.row(move |_, _| reveal.clone());
}

const SNIPPET: &str = "fun post(invoice: Invoice): Receipt {
    val rate = rateTable.lookup(invoice.currency)
        ?: throw MissingRateException(invoice.currency)
    return ledger.record(invoice, rate)
}";
const PATCH: &str = "@@ -41,3 +41,4 @@ fun post\n-    val rate = rates[invoice.currency] ?: defaultRate\n+    val rate = rateTable.lookup(invoice.currency)\n+        ?: throw MissingRateException(invoice.currency)\n     val amount = invoice.total.convert(rate)";
const LOG: [&str; 6] = [
    "[01] billing.InvoiceServiceTest > case 1 ........ ok",
    "[02] billing.InvoiceServiceTest > case 2 ........ ok",
    "[03] billing.InvoiceServiceTest > case 3 ........ ok",
    "[04] billing.InvoiceServiceTest > case 4 ........ ok",
    "[05] billing.InvoiceServiceTest > case 5 ........ ok",
    "[06] billing.InvoiceServiceTest > case 6 ........ ok",
];

// --- chat-thread ---------------------------------------------------------------------------------------------------

/// Web `useStream` pace for a model: 60 tokens per second, ~4 characters per token.
const TOKEN_EVERY: Duration = Duration::from_micros(16_667);
const TOKEN_CHARS: usize = 4;
/// Messages in the long thread.
const THREAD_LEN: usize = 500;

/// "Stream a reply": appends DEMO_ANSWER token by token to a new assistant message at the bottom of the thread;
/// when one answer is done, asks again. Stopped: no timer, no frames.
struct Streamer {
    thread: Entity<ChatThread>,
    task: Option<Task<()>>,
    replies: usize,
}

impl Streamer {
    fn set_playing(&mut self, playing: bool, cx: &mut Context<Self>) {
        if !playing {
            self.task = None;
            cx.notify();
            return;
        }
        let thread = self.thread.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(reply) = this.update(cx, |this, _| {
                    this.replies += 1;
                    this.replies
                }) else {
                    return;
                };
                let id: SharedString = format!("stream-{reply}").into();
                thread.update(cx, |thread, cx| {
                    thread.push(ChatMessageData::user(format!("stream-q{reply}"), "Summarise the refactor again, with the code."), cx);
                    thread.push(ChatMessageData::assistant(id.clone()).model("Apollo Deep").streaming(true), cx);
                });
                let mut at = 0;
                while at < DEMO_ANSWER.len() {
                    cx.background_executor().timer(TOKEN_EVERY).await;
                    let mut end = (at + TOKEN_CHARS).min(DEMO_ANSWER.len());
                    while !DEMO_ANSWER.is_char_boundary(end) {
                        end += 1;
                    }
                    let chunk = &DEMO_ANSWER[at..end];
                    at = end;
                    thread.update(cx, |thread, cx| thread.append(&id, chunk, cx));
                }
                thread.update(cx, |thread, cx| thread.finish(&id, cx));
                cx.background_executor().timer(Duration::from_millis(600)).await;
            }
        }));
        cx.notify();
    }
}

impl Render for Streamer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.task.is_some();
        let muted = cx.theme().color.fg_muted;
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                Button::new("thread-stream", if playing { "Stop streaming" } else { "Stream a reply" })
                    .leading(if playing { IconName::Pause } else { IconName::Play })
                    .selected(playing)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = this.task.is_none();
                        this.set_playing(next, cx);
                    })),
            )
            .child(
                Text::new("60 tokens/s at the bottom; scroll up to stop following, Jump to latest to resume.")
                    .size(TextSize::Sm)
                    .color(muted),
            )
    }
}

pub fn chat_thread(page: &mut Page, _window: &mut Window, cx: &mut App) {
    install_tool_calls(cx);
    let thread = cx.new(|cx| {
        ChatThread::new("long-thread", cx)
            .on_retry(|_, _, _| {})
            .on_copy(|_, _, _| {})
            .messages(long_thread(THREAD_LEN), cx)
    });
    let streamer = cx.new(|_| Streamer { thread: thread.clone(), task: None, replies: 0 });
    if std::env::var_os("KS_CHAT_STREAM").is_some_and(|v| v == "1") {
        streamer.update(cx, |s, cx| s.set_playing(true, cx));
    }
    page.row(move |_, _| streamer.clone());
    page.row(move |_, cx| {
        let theme = cx.theme();
        div()
            .h(px(640.))
            .flex()
            .flex_col()
            .rounded(px(theme.radius.card))
            .bg(theme.color.surface)
            .shadow(theme.depth.elevation[1].box_shadows())
            .overflow_hidden()
            .child(thread.clone())
    });
}

// --- markdown ------------------------------------------------------------------------------------------------------

pub fn markdown(page: &mut Page, _window: &mut Window, cx: &mut App) {
    // Twelve answers' worth of blocks: paragraphs, lists, code, tables, quotes.
    let source: String = (0..12).map(|i| format!("## Answer {}\n\n{DEMO_ANSWER}\n\n", i + 1)).collect();
    let doc: Arc<horizon_text::MarkdownDoc> = horizon_text::markdown(&source, cx);
    page.note(format!(
        "A {}-block answer (headings, lists, code, tables, quotes), one page row per block (MarkdownBlock), parsed once \
         from the content cache.",
        doc.blocks().len()
    ));
    for ix in 0..doc.blocks().len() {
        let doc = doc.clone();
        page.row(move |_, _| div().w(px(680.)).child(MarkdownBlock::new(("md-block", ix), doc.clone(), ix)));
    }
}
