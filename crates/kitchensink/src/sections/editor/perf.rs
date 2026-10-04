//! Perf workloads for the editor sections: a generated 10,000-line Kotlin file, 10,000 lines of ANSI test output, a
//! 200 lines/s stream into a terminal, and a live edit loop on a CodeEditor.

use super::framed;
use gpui::{App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Task, Window, div, px};
use horizon_core::prelude::*;
use horizon_editor::demo;
use horizon_editor::prelude::*;
use horizon_text::Language;
use std::fmt::Write;
use std::time::Duration;

/// A Kotlin file of at least `lines` lines (services with doc comments, annotations, strings, numbers, nesting);
/// returns the source and its line count.
pub fn big_kotlin(lines: usize) -> (String, usize) {
    let mut out = String::from("package com.horizon.billing\n\nimport java.time.Instant\nimport java.util.concurrent.ConcurrentHashMap\n\n");
    let mut i = 0;
    // `out` always ends with a newline, so its line count is its newline count (counted per block: recounting the
    // whole file each block was quadratic, most of the page's build time).
    let mut count = out.matches('\n').count();
    while count < lines {
        let block = out.len();
        let _ = write!(
            out,
            r#"/**
 * Posts converted line items for ledger {i}.
 * Rates come from the shared [RateTable]; see billing RFC-{rfc}.
 */
@Service
class InvoiceService{i}(
    private val rates: RateTable,
    private val ledger: Ledger,
) {{
    private val cache = ConcurrentHashMap<String, Receipt>()

    fun post(item: LineItem, currency: String): Receipt {{
        val rate = rates.lookup(currency)
            ?: error("no rate for $currency in ledger {i}")
        val amount = item.minor * rate.factor + {i}
        if (amount > MAX_MINOR) {{
            // hard ceiling: reject instead of clamping
            return Receipt.rejected(item.id, "over limit")
        }}
        return ledger.record(amount, currency).also {{ cache[item.id] = it }}
    }}

    companion object {{
        const val MAX_MINOR = {max}_000_00
        val STARTED: Instant = Instant.parse("2026-09-30T02:00:00Z")
    }}
}}

"#,
            rfc = 100 + i % 900,
            max = 50 + i % 50,
        );
        i += 1;
        count += out[block..].matches('\n').count();
    }
    (out, count + 1)
}

/// `lines` lines of a colourful test-runner log (SGR bold, dim, 30-37 / 90-97), some long enough to wrap.
pub fn big_log(lines: usize) -> String {
    let mut out = String::with_capacity(lines * 64);
    for i in 0..lines {
        if i > 0 {
            out.push('\n');
        }
        log_line(&mut out, i);
    }
    out
}

fn log_line(out: &mut String, i: usize) {
    let suite = i / 40;
    let _ = match i % 40 {
        0 => write!(out, "\u{1b}[1m> Task :billing:test\u{1b}[0m \u{1b}[2m(suite {suite})\u{1b}[0m"),
        13 => write!(out, "\u{1b}[1;31mFAIL\u{1b}[0m RateTableTest{suite} \u{203A} refresh clears the cache \u{1b}[2m({} ms)\u{1b}[0m", 10 + i % 90),
        14 => write!(out, "    \u{1b}[31mexpected 0 entries, but the cache still held 3 (RateTable.kt:{})\u{1b}[0m and the next lookup returned a stale rate for EUR that was refreshed at 02:00", 40 + i % 60),
        21 => write!(out, "\u{1b}[33mwarn\u{1b}[0m LegacyAdapterTest{suite} skipped: \u{1b}[90mdisabled on CI\u{1b}[0m"),
        33 => write!(out, "\u{1b}[94minfo\u{1b}[0m {} checks \u{00B7} {} ok \u{00B7} 1 failed", 38, 37),
        n if n % 7 == 3 => write!(out, "\u{1b}[90mCompiling {} sources\u{1b}[0m", 6 + n),
        n => write!(
            out,
            "\u{1b}[1;32mPASS\u{1b}[0m InvoiceServiceTest{suite} \u{203A} posts line item {n} \u{1b}[2m({} ms)\u{1b}[0m",
            5 + (i * 7) % 60
        ),
    };
}

/// Streams 200 lines/s of log into a terminal: 10 lines every 50 ms (one frame per tick).
pub struct Streamer {
    terminal: Entity<Terminal>,
    next: usize,
    task: Option<Task<()>>,
}

const TICK: Duration = Duration::from_millis(50);
const LINES_PER_TICK: usize = 10;

impl Streamer {
    pub fn new(terminal: Entity<Terminal>, play: bool, cx: &mut Context<Self>) -> Self {
        let mut this = Streamer { terminal, next: 10_000, task: None };
        if play {
            this.toggle(cx);
        }
        this
    }

    pub fn running(&self) -> bool {
        self.task.is_some()
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.task.take().is_none() {
            self.task = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let mut chunk = String::with_capacity(LINES_PER_TICK * 64);
        for _ in 0..LINES_PER_TICK {
            log_line(&mut chunk, self.next);
            chunk.push('\n');
            self.next += 1;
        }
        self.terminal.update(cx, |terminal, cx| terminal.push_ansi(&chunk, cx));
    }
}

/// A CodeEditor and a Type toggle: types a statement into line 11 one character per 50 ms through
/// `CodeEditor::splice_lines` (one re-highlighted line per keystroke), then restores the line and starts over.
pub struct EditDemo {
    editor: Entity<CodeEditor>,
    task: Option<Task<()>>,
    typed: usize,
}

const BASE: &str = "        val amount = item.minor * rate.factor";
const TYPED: &str = " /* converted */ + fee(\"EUR\", 0.25)";
const EDIT_LINE: usize = 10;

impl EditDemo {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            CodeEditor::new("edit", cx)
                .corner_radius(super::TRAY)
                .code(demo::CODE, Language::Kotlin)
                .caret_line(EDIT_LINE + 1)
                .default_breakpoints(demo::BREAKPOINTS)
        });
        EditDemo { editor, task: None, typed: 0 }
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.task.take().is_none() {
            self.task = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(50)).await;
                    if this.update(cx, |this, cx| this.step(cx)).is_err() {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    fn step(&mut self, cx: &mut Context<Self>) {
        self.typed = if self.typed >= TYPED.len() { 0 } else { self.typed + 1 };
        let line = format!("{BASE}{}", &TYPED[..self.typed]);
        self.editor.update(cx, |editor, cx| {
            editor.splice_lines(EDIT_LINE..EDIT_LINE + 1, [line.as_str()], cx);
        });
    }
}

impl Render for EditDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.task.is_some();
        let this = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex().child(
                Button::new("type", if running { "Stop" } else { "Type" }).size(Size::Sm).on_click(move |_, _, cx: &mut App| {
                    if let Some(this) = this.upgrade() {
                        this.update(cx, |this, cx| this.toggle(cx));
                    }
                }),
            ))
            .child(framed(320., cx).max_w(px(720.)).child(self.editor.clone()))
    }
}
