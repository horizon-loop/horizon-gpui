//! Terminal behaviour: typing and submitting commands, streamed ANSI output following the tail (and not once the
//! reader scrolled up), session tabs (uncontrolled and controlled).

use gpui::{
    AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, ScrollDelta, ScrollWheelEvent, Styled,
    TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::infra;
use horizon_core::prelude::*;
use horizon_editor::demo;
use horizon_editor::prelude::*;

struct Host {
    terminal: Entity<Terminal>,
    events: Vec<TerminalEvent>,
    _subscription: gpui::Subscription,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(560.)).h(px(300.)).flex().flex_col().child(self.terminal.clone())
    }
}

fn setup(cx: &mut TestAppContext, build: impl FnOnce(&mut Context<Terminal>) -> Terminal + 'static) -> (Entity<Host>, VisualTestContext) {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let mut host = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let terminal = cx.new(build);
            let entity = cx.new(|cx| {
                let subscription =
                    cx.subscribe(&terminal, |host: &mut Host, _, event: &TerminalEvent, _| host.events.push(event.clone()));
                Host { terminal, events: Vec::new(), _subscription: subscription }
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

fn terminal(host: &Entity<Host>, cx: &mut VisualTestContext) -> Entity<Terminal> {
    host.read_with(cx, |host, _| host.terminal.clone())
}

fn texts(terminal: &Entity<Terminal>, cx: &mut VisualTestContext) -> Vec<String> {
    terminal.read_with(cx, |t, _| t.output().iter().map(|l| l.text.to_string()).collect())
}

fn painted(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

#[gpui::test]
fn enter_submits_a_trimmed_command(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| Terminal::new("term", cx).lines(demo::terminal()).cwd(demo::CWD).input(true));
    let cx = &mut cx;
    let terminal = terminal(&host, cx);
    let before = texts(&terminal, cx).len();
    let at = cx.debug_bounds("terminal-input").expect("input painted").center();
    cx.simulate_click(at, Default::default());
    draw(cx);
    cx.simulate_input("  ls -la  ");
    cx.simulate_keystrokes("enter");
    draw(cx);
    let lines = terminal.read_with(cx, |t, _| t.output().to_vec());
    assert_eq!(lines.len(), before + 1);
    assert_eq!(lines.last().unwrap().text.as_ref(), "ls -la");
    assert!(lines.last().unwrap().prompt, "a typed command is a prompt line");
    let value = terminal.read_with(cx, |t, cx| t.input_state().unwrap().read(cx).value().to_string());
    assert_eq!(value, "", "the field clears");
    assert_eq!(host.read_with(cx, |h, _| h.events.clone()), [TerminalEvent::Command("ls -la".into())]);

    // Blank input submits nothing.
    cx.simulate_input("   ");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(texts(&terminal, cx).len(), before + 1);
}

#[gpui::test]
fn streamed_output_follows_the_tail_until_the_reader_scrolls_up(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| Terminal::new("term", cx).ansi(&"\u{1b}[32mok\u{1b}[0m line\n".repeat(2000)));
    let cx = &mut cx;
    let terminal = terminal(&host, cx);
    let count = |cx: &mut VisualTestContext| texts(&terminal, cx).len();
    // Initial output shows from the top (web: a plain overflow box).
    assert!(painted(cx, "terminal-head"), "starts at the top");
    assert!(!painted(cx, "terminal-tail"));
    // The first push jumps to the new output; later pushes follow it.

    // Chunks that split lines: complete lines appear, the tail waits.
    terminal.update(cx, |t, cx| t.push_ansi("\u{1b}[31mfail", cx));
    terminal.update(cx, |t, cx| t.push_ansi("ed\u{1b}[0m one\nhalf", cx));
    draw(cx);
    let lines = terminal.read_with(cx, |t, _| t.output().to_vec());
    assert_eq!(lines.last().unwrap().text.as_ref(), "failed one");
    assert_eq!(lines.last().unwrap().tone, Some(TerminalTone::Danger));
    assert!(painted(cx, "terminal-tail"), "jumps to the streamed output");
    terminal.update(cx, |t, cx| t.flush_ansi(cx));
    draw(cx);
    assert_eq!(texts(&terminal, cx).last().unwrap(), "half");
    assert!(painted(cx, "terminal-tail"));

    // The reader scrolls up: new output no longer moves the view.
    let at = point(px(200.), px(150.));
    cx.simulate_event(ScrollWheelEvent { position: at, delta: ScrollDelta::Pixels(point(px(0.), px(600.))), ..Default::default() });
    draw(cx);
    assert!(!painted(cx, "terminal-tail"));
    let before = count(cx);
    terminal.update(cx, |t, cx| t.push_lines((0..50).map(|i| TerminalLine::new(format!("more {i}"))), cx));
    draw(cx);
    assert_eq!(count(cx), before + 50);
    assert!(!painted(cx, "terminal-tail"), "scrolled up: stays put");

    // Scrolling back to the bottom re-engages following. Rows not laid out yet have no height in a GPUI list, so the
    // reader gets there in a few flicks, as with a real trackpad.
    for _ in 0..8 {
        cx.simulate_event(ScrollWheelEvent { position: at, delta: ScrollDelta::Pixels(point(px(0.), px(-2_000.))), ..Default::default() });
        draw(cx);
    }
    terminal.update(cx, |t, cx| t.push_lines([TerminalLine::new("newest")], cx));
    draw(cx);
    assert!(painted(cx, "terminal-tail"), "back at the bottom: follows again");
}

#[gpui::test]
fn session_tabs_select_with_the_keyboard(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| Terminal::new("term", cx).lines(demo::terminal()).tabs(["Local", "Tests"]));
    let cx = &mut cx;
    let terminal = terminal(&host, cx);
    assert!(painted(cx, "terminal-head"), "the active session shows the output");
    // Tab lands on the active session tab; Right selects the next one (Radix automatic activation).
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.simulate_keystrokes("right");
    draw(cx);
    assert_eq!(terminal.read_with(cx, |t, _| t.active()), 1);
    assert_eq!(host.read_with(cx, |h, _| h.events.clone()), [TerminalEvent::ActiveTabChange(1)]);
}

#[gpui::test]
fn controlled_session_tabs_only_report(cx: &mut TestAppContext) {
    let (host, mut cx) = setup(cx, |cx| Terminal::new("term", cx).lines(demo::terminal()).tabs(["Local", "Tests"]).active_tab(0));
    let cx = &mut cx;
    let terminal = terminal(&host, cx);
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    cx.simulate_keystrokes("right");
    draw(cx);
    assert_eq!(terminal.read_with(cx, |t, _| t.active()), 0, "controlled: the owner decides");
    assert_eq!(host.read_with(cx, |h, _| h.events.clone()), [TerminalEvent::ActiveTabChange(1)]);
    terminal.update(cx, |t, cx| t.set_active_tab(1, cx));
    draw(cx);
    assert_eq!(terminal.read_with(cx, |t, _| t.active()), 1);
}
