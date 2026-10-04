//! Fidelity stories for `horizon-editor` (cargo feature `editor`). Owned by the editor slice; see `crate::registry`.
//! Ports of `horizon-ui/.design-sync/previews/{CodeEditor,Minimap,Terminal}.tsx`. `DarkTheme` stories
//! paint the dark canvas themselves; compare them in dark only. Carets render at rest (visible): they blink only while
//! focused, and a shot has no focus.

use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_editor::demo;
use horizon_editor::prelude::*;
use horizon_text::{DiffKind, Language, highlight};
use std::rc::Rc;

pub const STORIES: &[Story] = &[
    CODE_WITH_MINIMAP,
    CODE_DIFF_AND_ERROR_LENS,
    CODE_WRAP_NO_GUTTER,
    CODE_DARK_THEME,
    MINIMAP_VIEWPORTS,
    MINIMAP_BESIDE_EDITOR,
    MINIMAP_DARK_THEME,
    TERMINAL_SESSIONS_AND_INPUT,
    TERMINAL_ANSI_OUTPUT,
    TERMINAL_FOCUSED_INPUT,
    TERMINAL_DARK_THEME,
];

/// The web panels' `rounded-hz-tray`, passed to the editors and terminals inside them (GPUI clips to rectangles).
const TRAY: f32 = horizon_core::tokens::RADIUS.tray;

/// Web `panel`: `flex overflow-hidden rounded-hz-tray bg-hz-surface shadow-hz-2` (column for editors).
pub(crate) fn panel(base: Div, cx: &App) -> impl IntoElement + ParentElement + Styled + use<> {
    let theme = cx.theme();
    Surface::on(base.flex().overflow_hidden(), theme.depth.elevation_on(2, theme.oklch.surface), theme.radius.tray)
}

/// Web `pad`: `padding: 16, paddingBottom: 24`.
fn pad() -> Div {
    div().flex().flex_col().pt(px(16.)).px(px(16.)).pb(px(24.))
}

/// Web DarkTheme wrapper: `pad` with `paddingBottom: 32` on `bg-hz-canvas`, filling the story box.
fn dark(base: Div, cx: &App) -> Div {
    base.pb(px(32.)).size_full().bg(cx.theme().color.canvas)
}

/// Web `cap`: `text-hz-xs text-hz-fg-subtle`.
fn caption(text: &'static str, cx: &App) -> Text {
    Text::new(text).size(TextSize::Xs).color(cx.theme().color.fg_subtle)
}

/// The web demo editor (`<CodeEditor />` with no content props): demo lines, caret 11, breakpoint 8.
pub(crate) fn demo_editor(id: &'static str, cx: &mut gpui::Context<CodeEditor>) -> CodeEditor {
    CodeEditor::new(id, cx)
        .corner_radius(TRAY)
        .lines(demo::code())
        .caret_line(demo::CARET_LINE)
        .default_breakpoints(demo::BREAKPOINTS)
}

// CodeEditor ----------------------------------------------------------------------------------------------------

pub const CODE_WITH_MINIMAP: Story = Story {
    component: "CodeEditor",
    story: "WithMinimap",
    width: 624.,
    height: 460.,
    build: |_, cx| {
        let editor = cx.new(|cx| demo_editor("editor", cx).show_minimap(true));
        element_fn(move |_, cx| pad().child(panel(div().flex_col().h(px(420.)), cx).child(editor.clone())))
    },
};

pub const CODE_DIFF_AND_ERROR_LENS: Story = Story {
    component: "CodeEditor",
    story: "DiffAndErrorLens",
    width: 547.,
    height: 200.,
    build: |_, cx| {
        let lines: Vec<CodeLine> = highlight(demo::DIFF_SAMPLE, Language::Kotlin)
            .into_iter()
            .enumerate()
            .map(|(i, line)| match i {
                2 => CodeLine::new(line).diff(DiffKind::Removed).marker(VcsMarker::Deleted),
                3 => CodeLine::new(line).diff(DiffKind::Added).marker(VcsMarker::Added),
                _ => CodeLine::new(line),
            })
            .collect();
        let editor = cx.new(|cx| {
            CodeEditor::new("editor", cx)
                .corner_radius(TRAY)
                .font_size(EditorFontSize::Sm)
                .first_line(9)
                .lines(lines)
                .breakpoints([10])
                .inline_hint(12, |_, cx| {
                    let c = cx.theme().color;
                    div().rounded_full().bg(c.danger_tint).px(px(8.)).py(px(2.)).text_color(c.danger_fg).child("no rate for currency")
                })
        });
        element_fn(move |_, cx| pad().child(panel(div().flex_col().h(px(160.)), cx).child(editor.clone())))
    },
};

pub const CODE_WRAP_NO_GUTTER: Story = Story {
    component: "CodeEditor",
    story: "WrapNoGutter",
    width: 748.,
    height: 200.,
    build: |_, cx| {
        let first = cx.new(|cx| {
            let added = highlight(
                "val message = \"a long string literal that has to wrap inside this narrow panel\"",
                Language::Kotlin,
            );
            let ghost = highlight("return ledger.record(amount, currency, reference)", Language::Kotlin);
            CodeEditor::new("wrap-gutter", cx).corner_radius(TRAY).wrap(true).font_size(EditorFontSize::Sm).lines(vec![
                CodeLine::new(added[0].clone()).diff(DiffKind::Added).marker(VcsMarker::Added),
                CodeLine::new(ghost[0].clone()).ghost(".also { audit(it) }"),
            ])
        });
        let second = cx.new(|cx| {
            CodeEditor::new("wrap-json", cx)
                .corner_radius(TRAY)
                .font_size(EditorFontSize::Md)
                .wrap(true)
                .show_gutter(false)
                .selection(2..=2)
                .code("{\n  \"currency\": \"EUR\", \"factor\": 1.0842, \"refreshed\": \"2026-09-30T02:00:00Z\"\n}", Language::Json)
        });
        element_fn(move |_, cx| {
            pad()
                .flex_row()
                .gap(px(16.))
                .child(panel(div().flex_col().h(px(160.)).w(px(360.)), cx).child(first.clone()))
                .child(panel(div().flex_col().h(px(160.)).w(px(340.)), cx).child(second.clone()))
        })
    },
};

pub const CODE_DARK_THEME: Story = Story {
    component: "CodeEditor",
    story: "DarkTheme",
    width: 624.,
    height: 408.,
    build: |_, cx| {
        let editor = cx.new(|cx| demo_editor("editor", cx).show_minimap(true));
        element_fn(move |_, cx| dark(pad(), cx).child(panel(div().flex_col().h(px(360.)), cx).child(editor.clone())))
    },
};

// Minimap -------------------------------------------------------------------------------------------------------

/// Web `row`: `flex gap-6 p-4 pb-6 items-start`.
fn minimap_row() -> Div {
    div().flex().flex_row().gap(px(24.)).pt(px(16.)).px(px(16.)).pb(px(24.)).items_start()
}

fn minimap_panel(id: &'static str, lines: &Rc<Vec<CodeLine>>, viewport: std::ops::RangeInclusive<usize>, cx: &App) -> impl IntoElement {
    panel(div().h(px(110.)), cx).child(Minimap::new(id, lines.clone()).viewport(viewport))
}

pub const MINIMAP_VIEWPORTS: Story = Story {
    component: "Minimap",
    story: "Viewports",
    width: 381.,
    height: 172.,
    build: |_, _| {
        let demo_lines = Rc::new(demo::code());
        let rate_table = Rc::new(code_lines(demo::RATE_TABLE, Language::Kotlin));
        element_fn(move |_, cx| {
            let column = |label, panel| div().flex().flex_col().gap(px(8.)).child(caption(label, cx)).child(panel);
            minimap_row()
                .child(column("Top (lines 1-12)", minimap_panel("top", &demo_lines, 1..=12, cx).into_any_element()))
                .child(column("Middle (lines 7-14)", minimap_panel("middle", &demo_lines, 7..=14, cx).into_any_element()))
                .child(column(
                    "RateTable.kt (lines 4-10)",
                    minimap_panel("rates", &rate_table, 4..=10, cx).into_any_element(),
                ))
        })
    },
};

pub const MINIMAP_BESIDE_EDITOR: Story = Story {
    component: "Minimap",
    story: "BesideEditor",
    width: 590.,
    height: 362.,
    build: |_, cx| {
        let editor = cx.new(|cx| demo_editor("editor", cx).show_minimap(true).font_size(EditorFontSize::Sm));
        element_fn(move |_, cx| {
            div()
                .flex()
                .flex_col()
                .pt(px(16.))
                .px(px(16.))
                .pb(px(24.))
                .child(div().pb(px(8.)).child(caption("Inside CodeEditor (showMinimap)", cx)))
                .child(panel(div().flex_col().h(px(300.)).max_w(px(640.)), cx).child(editor.clone()))
        })
    },
};

pub const MINIMAP_DARK_THEME: Story = Story {
    component: "Minimap",
    story: "DarkTheme",
    width: 184.,
    height: 158.,
    build: |_, _| {
        let demo_lines = Rc::new(demo::code());
        let rate_table = Rc::new(code_lines(demo::RATE_TABLE, Language::Kotlin));
        element_fn(move |_, cx| {
            dark(minimap_row(), cx)
                .child(minimap_panel("demo", &demo_lines, 1..=12, cx))
                .child(minimap_panel("rates", &rate_table, 4..=10, cx))
        })
    },
};

// Terminal ------------------------------------------------------------------------------------------------------

/// The web demo terminal (`<Terminal tabs input />`): demo lines in the demo cwd.
pub(crate) fn demo_terminal(id: &'static str, cx: &mut gpui::Context<Terminal>) -> Terminal {
    Terminal::new(id, cx).corner_radius(TRAY).lines(demo::terminal()).cwd(demo::CWD)
}

pub const TERMINAL_SESSIONS_AND_INPUT: Story = Story {
    component: "Terminal",
    story: "SessionsAndInput",
    width: 510.,
    height: 340.,
    build: |_, cx| {
        let terminal = cx.new(|cx| demo_terminal("terminal", cx).tabs(["Local", "Tests"]).input(true));
        element_fn(move |_, cx| pad().child(panel(div().flex_col().h(px(300.)), cx).child(terminal.clone())))
    },
};

pub const TERMINAL_ANSI_OUTPUT: Story = Story {
    component: "Terminal",
    story: "AnsiOutput",
    width: 244.,
    height: 210.,
    build: |_, cx| {
        let terminal = cx.new(|cx| {
            Terminal::new("terminal", cx).corner_radius(TRAY).ansi(demo::ANSI_SAMPLE)
        });
        element_fn(move |_, cx| pad().child(panel(div().flex_col().h(px(170.)), cx).child(terminal.clone())))
    },
};

pub const TERMINAL_FOCUSED_INPUT: Story = Story {
    component: "Terminal",
    story: "FocusedInput",
    width: 433.,
    height: 240.,
    build: |_, cx| {
        let terminal = cx.new(|cx| {
            Terminal::new("terminal", cx).corner_radius(TRAY).input(true).state(ControlState::Focused).cwd(demo::CWD).lines([
                TerminalLine::command("./build test --only RateTableTest"),
                TerminalLine::new("Compiling 6 sources").tone(TerminalTone::Muted),
                TerminalLine::new("\u{2713} RateTableTest \u{203A} caches lookups  (8 ms)").tone(TerminalTone::Success),
                TerminalLine::new("\u{2713} RateTableTest \u{203A} refresh clears the cache  (11 ms)").tone(TerminalTone::Success),
                TerminalLine::new("2 checks \u{00B7} 2 ok").tone(TerminalTone::Info),
            ])
        });
        element_fn(move |_, cx| pad().child(panel(div().flex_col().h(px(200.)), cx).child(terminal.clone())))
    },
};

pub const TERMINAL_DARK_THEME: Story = Story {
    component: "Terminal",
    story: "DarkTheme",
    width: 510.,
    height: 348.,
    build: |_, cx| {
        let terminal = cx.new(|cx| demo_terminal("terminal", cx).tabs(["Local", "Tests"]).input(true));
        element_fn(move |_, cx| dark(pad(), cx).child(panel(div().flex_col().h(px(300.)), cx).child(terminal.clone())))
    },
};
