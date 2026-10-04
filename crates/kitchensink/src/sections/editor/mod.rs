//! Gallery sections for `horizon-editor` (cargo feature `editor`). Owned by the editor slice; see `crate::registry`.
//!
//! - `code-editor`: the web stories, then the perf case: a 10,000-line Kotlin file with a minimap (scroll it: rows
//!   are virtualized, the minimap tiles are rasterized once and only its viewport rect moves) and a live edit demo
//!   (incremental re-highlight).
//! - `terminal`: the web stories, then the perf case: 10,000 lines of ANSI output with an input line, and a toggle
//!   that streams 200 lines/s into it (follows the tail). `KS_STREAM=1` starts the stream when the page opens (for
//!   `measure terminal`: frame cost while streaming).
//!
//! The perf demos come first on their pages so `measure <section>` (pointer at the content centre) scrolls them; the
//! editor and terminal contain their scrolling (the page doesn't move under them).

mod perf;

use crate::registry::{Page, Section};
use gpui::{App, AppContext, ParentElement, Styled, Window, div, px};
use horizon_core::prelude::*;
use horizon_editor::demo;
use horizon_editor::prelude::*;
use horizon_text::{DiffKind, Language, highlight};
use perf::{EditDemo, Streamer, big_kotlin, big_log};
use std::rc::Rc;

pub const SECTIONS: &[Section] = &[
    Section { id: "code-editor", title: "Code editor", build: code_editor },
    Section { id: "terminal", title: "Terminal", build: terminal },
];

/// The web panels' `rounded-hz-tray`, passed to the editors and terminals inside them (GPUI clips to rectangles).
const TRAY: f32 = horizon_core::tokens::RADIUS.tray;

/// A panel like the web previews': `rounded-hz-tray bg-hz-surface shadow-hz-2`, clipping.
fn framed(height: f32, cx: &App) -> impl gpui::IntoElement + ParentElement + Styled + use<> {
    let theme = cx.theme();
    let base = div().flex().flex_col().overflow_hidden().h(px(height));
    Surface::on(base, theme.depth.elevation_on(2, theme.oklch.surface), theme.radius.tray)
}

fn code_editor(page: &mut Page, _window: &mut Window, cx: &mut App) {
    page.note(
        "A read-only code surface on horizon-text's highlighter: virtualized rows (uniform_list), indent guides and the \
         focus ring painted by one canvas per frame, a caret that blinks only while focused, and a minimap rasterized \
         once into image tiles.",
    );

    let (code, lines) = big_kotlin(10_000);
    let big = cx.new(|cx| {
        CodeEditor::new("big", cx).corner_radius(TRAY).code(&code, Language::Kotlin).show_minimap(true).caret_line(12)
    });
    let count = lines;
    page.demo(format!("Perf: {count} lines of Kotlin with a minimap (scroll inside it)"), move |_, cx| {
        framed(560., cx).child(big.clone())
    });

    let edit = cx.new(|cx| EditDemo::new(cx));
    page.demo("Live edit: Type appends to line 11 every 50 ms (Highlighter::splice re-highlights only that line)", move |_, _| {
        edit.clone()
    });

    page.heading("Demo file", Some("The web default: VCS markers, a breakpoint, the caret row and a ghost suggestion."));
    let demo_editor = cx.new(|cx| {
        CodeEditor::new("demo", cx)
            .corner_radius(TRAY)
            .lines(demo::code())
            .caret_line(demo::CARET_LINE)
            .default_breakpoints(demo::BREAKPOINTS)
            .show_minimap(true)
    });
    page.demo("Click a gutter dot to toggle a breakpoint; Tab to the gutter for Up/Down/Enter", move |_, cx| {
        framed(420., cx).child(demo_editor.clone())
    });

    page.heading("Diff and error lens", None);
    let diff = cx.new(|cx| {
        let lines: Vec<CodeLine> = highlight(demo::DIFF_SAMPLE, Language::Kotlin)
            .into_iter()
            .enumerate()
            .map(|(i, line)| match i {
                2 => CodeLine::new(line).diff(DiffKind::Removed).marker(VcsMarker::Deleted),
                3 => CodeLine::new(line).diff(DiffKind::Added).marker(VcsMarker::Added),
                _ => CodeLine::new(line),
            })
            .collect();
        CodeEditor::new("diff", cx).corner_radius(TRAY).font_size(EditorFontSize::Sm).first_line(9).lines(lines).breakpoints([10]).inline_hint(
            12,
            |_, cx| {
                let c = cx.theme().color;
                div().rounded_full().bg(c.danger_tint).px(px(8.)).py(px(2.)).text_color(c.danger_fg).child("no rate for currency")
            },
        )
    });
    page.demo("12px, first line 9, controlled breakpoint, inline hint", move |_, cx| framed(160., cx).max_w(px(560.)).child(diff.clone()));

    page.heading("Wrapping", Some("Wrapped rows are a list() of measured rows; the ghost chip and hints take a reserved line."));
    let wrap_a = cx.new(|cx| {
        let added =
            highlight("val message = \"a long string literal that has to wrap inside this narrow panel\"", Language::Kotlin);
        let ghost = highlight("return ledger.record(amount, currency, reference)", Language::Kotlin);
        CodeEditor::new("wrap-a", cx).corner_radius(TRAY).wrap(true).font_size(EditorFontSize::Sm).lines(vec![
            CodeLine::new(added[0].clone()).diff(DiffKind::Added).marker(VcsMarker::Added),
            CodeLine::new(ghost[0].clone()).ghost(".also { audit(it) }"),
        ])
    });
    let wrap_b = cx.new(|cx| {
        CodeEditor::new("wrap-b", cx).corner_radius(TRAY).font_size(EditorFontSize::Md).wrap(true).show_gutter(false).selection(2..=2).code(
            "{\n  \"currency\": \"EUR\", \"factor\": 1.0842, \"refreshed\": \"2026-09-30T02:00:00Z\"\n}",
            Language::Json,
        )
    });
    page.row(move |_, cx| {
        div()
            .flex()
            .gap(px(16.))
            .child(framed(160., cx).w(px(360.)).child(wrap_a.clone()))
            .child(framed(160., cx).w(px(340.)).child(wrap_b.clone()))
    });

    page.heading("Minimap", Some("One 2px row per line; the viewport rect is the only thing that moves."));
    let demo_lines = Rc::new(demo::code());
    let rate_table = Rc::new(code_lines(demo::RATE_TABLE, Language::Kotlin));
    page.row(move |_, cx| {
        let fg_subtle = cx.theme().color.fg_subtle;
        let column = |label: &'static str, minimap: Minimap| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(Text::new(label).size(TextSize::Xs).color(fg_subtle))
                .child(framed(110., cx).flex_row().child(minimap))
        };
        div()
            .flex()
            .items_start()
            .gap(px(24.))
            .child(column("Top (lines 1-12)", Minimap::new("mm-top", demo_lines.clone()).viewport(1..=12)))
            .child(column("Middle (lines 7-14)", Minimap::new("mm-mid", demo_lines.clone()).viewport(7..=14)))
            .child(column("RateTable.kt (lines 4-10)", Minimap::new("mm-rates", rate_table.clone()).viewport(4..=10)))
    });
}

fn terminal(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let play = std::env::var_os("KS_STREAM").is_some_and(|v| v == "1");
    page.note(
        "Output is a list() of ANSI-styled lines (one StyledText each) that follows the tail; new output splices only \
         the new rows. The input is gpui-base's text engine under a block caret that blinks only while focused.",
    );

    let big = cx.new(|cx| Terminal::new("big", cx).corner_radius(TRAY).ansi(&big_log(10_000)).cwd(demo::CWD).input(true));
    let streamer = cx.new(|cx| Streamer::new(big.clone(), play, cx));
    page.demo("Perf: 10,000 lines of ANSI output + input (scroll inside it)", {
        let streamer = streamer.clone();
        move |_, cx| {
            let running = streamer.read(cx).running();
            let streamer = streamer.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div().flex().child(
                        Button::new("stream", if running { "Stop streaming" } else { "Stream 200 lines/s" })
                            .size(Size::Sm)
                            .on_click(move |_, _, cx| streamer.update(cx, |s, cx| s.toggle(cx))),
                    ),
                )
                .child(framed(520., cx).child(big.clone()))
        }
    });

    page.heading("Sessions and input", Some("Underline tabs; Enter appends the command as a prompt line."));
    let sessions = cx.new(|cx| {
        Terminal::new("sessions", cx).corner_radius(TRAY).lines(demo::terminal()).cwd(demo::CWD).tabs(["Local", "Tests"]).input(true)
    });
    page.demo("Type a command and press Enter", move |_, cx| framed(300., cx).max_w(px(560.)).child(sessions.clone()));

    page.heading("ANSI output", Some("SGR bold, dim, 30-37 / 90-97; other escapes are dropped."));
    let ansi = cx.new(|cx| {
        Terminal::new("ansi", cx).corner_radius(TRAY).ansi(demo::ANSI_SAMPLE)
    });
    page.demo("parseAnsi", move |_, cx| framed(170., cx).w(px(320.)).child(ansi.clone()));

    page.heading("Focused look", Some("state=Focused: ring and solid block caret, without focus (docs and mocks)."));
    let focused = cx.new(|cx| {
        Terminal::new("focused", cx).corner_radius(TRAY).input(true).state(ControlState::Focused).cwd(demo::CWD).lines([
            TerminalLine::command("./build test --only RateTableTest"),
            TerminalLine::new("Compiling 6 sources").tone(TerminalTone::Muted),
            TerminalLine::new("2 checks \u{00B7} 2 ok").tone(TerminalTone::Info),
        ])
    });
    page.demo("Static focused state", move |_, cx| framed(140., cx).max_w(px(480.)).child(focused.clone()));
}
