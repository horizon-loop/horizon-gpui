//! CodeEditor behaviour: breakpoints (pointer, controlled and uncontrolled, gutter keys), virtualized rows on a long
//! file, incremental edits that keep untouched lines, and the minimap rendering beside it.

use gpui::{
    AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
    Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::infra;
use horizon_core::prelude::*;
use horizon_editor::demo;
use horizon_editor::prelude::*;
use horizon_text::Language;
use std::sync::Arc;

struct Host {
    editor: Entity<CodeEditor>,
    events: Vec<CodeEditorEvent>,
    _subscription: gpui::Subscription,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(640.)).h(px(400.)).flex().flex_col().child(self.editor.clone())
    }
}

fn setup(cx: &mut TestAppContext, build: impl FnOnce(&mut Context<CodeEditor>) -> CodeEditor + 'static) -> (Entity<Host>, VisualTestContext) {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let mut host = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let editor = cx.new(build);
            let entity = cx.new(|cx| {
                let subscription =
                    cx.subscribe(&editor, |host: &mut Host, _, event: &CodeEditorEvent, _| host.events.push(event.clone()));
                Host { editor, events: Vec::new(), _subscription: subscription }
            });
            host = Some(entity.clone());
            infra::window_root(entity.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    (host.unwrap(), cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn editor(host: &Entity<Host>, cx: &mut VisualTestContext) -> Entity<CodeEditor> {
    host.read_with(cx, |host, _| host.editor.clone())
}

fn breakpoints(host: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<usize> {
    let editor = editor(host, cx);
    editor.read_with(cx, |editor, _| editor.current_breakpoints().iter().copied().collect())
}

fn events(host: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<CodeEditorEvent> {
    host.read_with(cx, |host, _| host.events.clone())
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` not painted")).center();
    cx.simulate_click(at, Default::default());
    draw(cx);
}

fn painted(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn demo_editor(cx: &mut Context<CodeEditor>) -> CodeEditor {
    CodeEditor::new("editor", cx).lines(demo::code()).caret_line(demo::CARET_LINE).default_breakpoints(demo::BREAKPOINTS)
}

#[gpui::test]
fn clicking_the_gutter_toggles_uncontrolled_breakpoints(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, demo_editor);
    let cx = &mut cx;
    assert_eq!(breakpoints(&host, cx), [8]);
    click(cx, "bp-3");
    assert_eq!(breakpoints(&host, cx), [3, 8]);
    click(cx, "bp-8");
    assert_eq!(breakpoints(&host, cx), [3]);
    assert_eq!(events(&host, cx), [CodeEditorEvent::ToggleBreakpoint(3), CodeEditorEvent::ToggleBreakpoint(8)]);
}

#[gpui::test]
fn controlled_breakpoints_only_report(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| CodeEditor::new("editor", cx).code(demo::DIFF_SAMPLE, Language::Kotlin).first_line(9).breakpoints([10]));
    let cx = &mut cx;
    click(cx, "bp-12");
    assert_eq!(breakpoints(&host, cx), [10], "controlled: the owner decides");
    assert_eq!(events(&host, cx), [CodeEditorEvent::ToggleBreakpoint(12)]);
    // The owner applies it.
    let editor = editor(&host, cx);
    editor.update(cx, |editor, cx| editor.set_breakpoints([10, 12], cx));
    draw(cx);
    assert_eq!(breakpoints(&host, cx), [10, 12]);
}

#[gpui::test]
fn gutter_keys_move_the_stop_and_toggle(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, demo_editor);
    let cx = &mut cx;
    let editor = editor(&host, cx);
    let gutter = editor.read_with(cx, |editor, _| editor.gutter_focus_handle().clone());
    cx.update(|window, cx| window.focus(&gutter, cx));
    draw(cx);
    // The stop starts on the caret line (11): Up twice → 9, Enter toggles it; Home → 1, Space toggles it.
    cx.simulate_keystrokes("up up enter");
    draw(cx);
    assert_eq!(breakpoints(&host, cx), [8, 9]);
    cx.simulate_keystrokes("home space");
    draw(cx);
    assert_eq!(breakpoints(&host, cx), [1, 8, 9]);
    // End then Down stays on the last line.
    cx.simulate_keystrokes("end down enter");
    draw(cx);
    let last = editor.read_with(cx, |editor, _| editor.code_lines().len());
    assert_eq!(breakpoints(&host, cx), [1, 8, 9, last]);
}

#[gpui::test]
fn long_files_build_only_the_rows_in_view(cx: &mut TestAppContext) {
    let code: String = (0..10_000).map(|i| format!("val line{i} = {i} // row {i}\n")).collect();
    let (host, mut cx) = setup(cx, move |cx| CodeEditor::new("editor", cx).code(&code, Language::Kotlin).show_minimap(true));
    let cx = &mut cx;
    assert!(painted(cx, "line-1"));
    assert!(!painted(cx, "line-5000"), "rows far below the viewport are not built");
    let editor = editor(&host, cx);
    let visible = editor.read_with(cx, |editor, _| editor.visible_lines()).expect("painted");
    assert!(visible.clone().count() < 40, "only the rows in view are built: {visible:?}");
    assert!(!painted(cx, "line-40"));

    editor.update(cx, |editor, cx| editor.scroll_to_line(5000, cx));
    draw(cx);
    assert!(painted(cx, "line-5000"));
    assert!(!painted(cx, "line-1"));
    let visible = editor.read_with(cx, |editor, _| editor.visible_lines()).expect("painted");
    assert!(visible.contains(&5000), "visible lines {visible:?} include the revealed line");
}

#[gpui::test]
fn edits_rehighlight_only_what_changed(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| CodeEditor::new("editor", cx).code(demo::CODE, Language::Kotlin).show_minimap(true));
    let cx = &mut cx;
    let editor = editor(&host, cx);
    let before = editor.read_with(cx, |editor, _| editor.code_lines().clone());
    let revision = editor.read_with(cx, |editor, _| editor.revision());

    // An in-line edit re-highlights that one line; every other line keeps its highlighted text (same Arc).
    let changed = editor.update(cx, |editor, cx| editor.splice_lines(10..11, ["        val amount = item.minor * 2"], cx));
    draw(cx);
    assert_eq!(changed, 10..11);
    let after = editor.read_with(cx, |editor, _| editor.code_lines().clone());
    assert_eq!(after.len(), before.len());
    for ix in (0..after.len()).filter(|ix| *ix != 10) {
        assert!(Arc::ptr_eq(&after[ix].line.text, &before[ix].line.text), "line {ix} untouched");
    }
    assert_eq!(after[10].text(), "        val amount = item.minor * 2");
    assert!(editor.read_with(cx, |editor, _| editor.revision()) > revision);

    // Opening a block comment re-highlights down to where the tokenizer state converges (the end here).
    // Opening a block comment re-highlights down to where it closes: the doc comment's `*/` on line 7 (index 6).
    let changed = editor.update(cx, |editor, cx| editor.splice_lines(2..3, ["    /* open"], cx));
    assert_eq!(changed, 2..7, "re-highlighted until the tokenizer state converges");
    let lines = editor.read_with(cx, |editor, _| editor.code_lines().clone());
    assert!(lines[3].line.spans.iter().all(|s| s.kind == horizon_text::SyntaxKind::Comment), "inside the comment now");
    assert!(Arc::ptr_eq(&lines[8].line.text, &before[8].line.text), "after convergence: untouched");
    let changed = editor.update(cx, |editor, cx| editor.splice_lines(2..3, ["    private val a = 1", "    private val b = 2"], cx));
    draw(cx);
    assert_eq!(changed.start, 2);
    assert_eq!(editor.read_with(cx, |editor, _| editor.code_lines().len()), before.len() + 1);
}

#[gpui::test]
fn decorated_lines_render_in_both_modes(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| {
        CodeEditor::new("editor", cx)
            .lines(demo::code())
            .caret_line(demo::CARET_LINE)
            .selection(2..=3)
            .inline_hint(10, |_, _| div().child("hint"))
            .show_minimap(true)
    });
    let cx = &mut cx;
    assert!(painted(cx, "line-12"), "the ghost line renders");
    let editor = editor(&host, cx);
    // Switching to wrapped rows (a list) keeps every line reachable.
    editor.update(cx, |editor, cx| {
        let lines = editor.code_lines().as_ref().clone();
        *editor = CodeEditor::new("wrapped", cx).lines(lines).wrap(true).show_gutter(false);
        cx.notify();
    });
    draw(cx);
    assert!(painted(cx, "line-1"));
    assert!(!painted(cx, "bp-1"), "no gutter");
}
