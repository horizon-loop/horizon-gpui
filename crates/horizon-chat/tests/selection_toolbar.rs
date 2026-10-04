//! SelectionToolbar behaviour: pointer activation passes the action id and the selected text; the bar is one tab stop
//! with Left / Right (clamped), Home / End and Enter / Space over "Describe edits" and the actions; closed, it has no
//! bar to focus.

use gpui::{
    AppContext, Bounds, Context, InputEvent, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement,
    Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px,
    size,
};
use horizon_chat::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<(String, String)>>>;

struct Host {
    open: bool,
    log: Log,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        div().size_full().flex().child(
            SelectionToolbar::new("selection", "rates.lookup(currency)")
                .open(self.open)
                .actions([
                    SelectionToolbarAction::new("ask", "Ask").ai(true).shortcut("⌘L"),
                    SelectionToolbarAction::new("explain", "Explain").ai(true),
                    SelectionToolbarAction::new("copy", "Copy").shortcut("⌘C"),
                ])
                .on_action(move |id: &SharedString, text: &SharedString, _, _| {
                    log.borrow_mut().push((id.to_string(), text.to_string()))
                }),
        )
    }
}

fn setup(cx: &mut TestAppContext, open: bool) -> (Log, VisualTestContext) {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let host_log = log.clone();
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(400.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let host = cx.new(|_| Host { open, log: host_log });
            infra::window_root(host.into(), window, cx)
        })
        .unwrap()
    });
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    (log, cx)
}

fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

fn ids(log: &Log) -> Vec<String> {
    log.borrow().iter().map(|(id, _)| id.clone()).collect()
}

#[gpui::test]
fn clicking_describe_reports_it_with_the_text(cx: &mut TestAppContext) {
    let (log, mut cx) = setup(cx, true);
    // The bar is the first row (48px tall, `pl-4`): "Describe edits" starts 16px in.
    cx.simulate_click(point(px(40.), px(24.)), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(*log.borrow(), vec![(SelectionToolbar::DESCRIBE.to_string(), "rates.lookup(currency)".to_string())]);
}

#[gpui::test]
fn enter_runs_describe_first(cx: &mut TestAppContext) {
    let (log, mut cx) = setup(cx, true);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(ids(&log), vec!["describe"]);
}

#[gpui::test]
fn arrows_move_along_the_bar_and_clamp(cx: &mut TestAppContext) {
    let (log, mut cx) = setup(cx, true);
    tab(&mut cx);
    press(&mut cx, "left");
    press(&mut cx, "space");
    press(&mut cx, "right");
    press(&mut cx, "right");
    press(&mut cx, "enter");
    for _ in 0..5 {
        press(&mut cx, "right");
    }
    press(&mut cx, "enter");
    assert_eq!(ids(&log), vec!["describe", "explain", "copy"], "Left clamps at the start, Right at the end");
}

#[gpui::test]
fn home_and_end_jump_to_the_ends(cx: &mut TestAppContext) {
    let (log, mut cx) = setup(cx, true);
    tab(&mut cx);
    press(&mut cx, "end");
    press(&mut cx, "enter");
    press(&mut cx, "home");
    press(&mut cx, "enter");
    assert_eq!(ids(&log), vec!["copy", "describe"]);
}

#[gpui::test]
fn a_click_moves_the_tab_stop(cx: &mut TestAppContext) {
    let (log, mut cx) = setup(cx, true);
    tab(&mut cx);
    press(&mut cx, "end");
    // A click on "Describe edits" runs it and takes the stop back to the start.
    cx.simulate_click(point(px(40.), px(24.)), Modifiers::none());
    cx.run_until_parked();
    press(&mut cx, "right");
    press(&mut cx, "enter");
    assert_eq!(ids(&log), vec!["describe", "ask"]);
}

#[gpui::test]
fn closed_toolbar_has_nothing_to_focus(cx: &mut TestAppContext) {
    let (log, mut cx) = setup(cx, false);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert!(log.borrow().is_empty());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
}
