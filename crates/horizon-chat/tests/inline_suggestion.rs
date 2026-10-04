//! InlineSuggestion behaviour under the real window root (gpui-base Tab cycling, overlay Escape): while pending, the
//! focused group takes Tab (accept), Escape (dismiss) and Option+Down (next, only with alternatives); once accepted or
//! dismissed it takes nothing, so Tab moves focus on again; a new suggestion is pending again.

use gpui::{
    AppContext, Bounds, Context, Entity, FocusHandle, InputEvent, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point,
    px, size, prelude::*,
};
use horizon_chat::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use horizon_text::{HighlightedLine, Language, highlight};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<&'static str>>>;

fn kotlin(lines: &[&str]) -> Vec<HighlightedLine> {
    lines.iter().map(|line| highlight(line, Language::Kotlin).remove(0)).collect()
}

struct Host {
    suggestion: Vec<HighlightedLine>,
    total: usize,
    log: Log,
    elsewhere: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (accept, reject, next) = (self.log.clone(), self.log.clone(), self.log.clone());
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                InlineSuggestion::new("suggestion")
                    .before(kotlin(&["fun post(invoice: Invoice): Receipt {"]))
                    .suggestion(self.suggestion.clone())
                    .total(self.total)
                    .on_accept(move |_, _| accept.borrow_mut().push("accept"))
                    .on_reject(move |_, _| reject.borrow_mut().push("reject"))
                    .on_next(move |_, _| next.borrow_mut().push("next")),
            )
            .child(div().id("elsewhere").track_focus(&self.elsewhere.clone().tab_stop(true)).size(px(40.)))
    }
}

struct Harness {
    host: Entity<Host>,
    log: Log,
    cx: VisualTestContext,
}

fn setup(cx: &mut TestAppContext, total: usize) -> Harness {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let host_log = log.clone();
    let mut host = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(700.), px(400.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| Host {
                suggestion: kotlin(&["    return ledger.record(invoice)", "}"]),
                total,
                log: host_log,
                elsewhere: cx.focus_handle(),
            });
            host = Some(view.clone());
            infra::window_root(view.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    // Focus the group (the first tab stop).
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    Harness { host: host.unwrap(), log, cx }
}

fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

fn focus_is_elsewhere(h: &mut Harness) -> bool {
    let elsewhere = h.host.read_with(&h.cx, |host, _| host.elsewhere.clone());
    h.cx.update(|window, _| elsewhere.is_focused(window))
}

#[gpui::test]
fn tab_accepts_then_moves_focus_natively(cx: &mut TestAppContext) {
    let mut h = setup(cx, 1);
    press(&mut h.cx, "tab");
    assert_eq!(*h.log.borrow(), vec!["accept"]);
    assert!(!focus_is_elsewhere(&mut h), "the accepting Tab stays on the group");
    press(&mut h.cx, "tab");
    assert_eq!(*h.log.borrow(), vec!["accept"], "accepted: Tab is not taken again");
    assert!(focus_is_elsewhere(&mut h), "the next Tab moves focus on");
}

#[gpui::test]
fn escape_dismisses_once(cx: &mut TestAppContext) {
    let mut h = setup(cx, 1);
    press(&mut h.cx, "escape");
    press(&mut h.cx, "escape");
    press(&mut h.cx, "tab");
    assert_eq!(*h.log.borrow(), vec!["reject"], "dismissed: neither Escape nor Tab is taken again");
}

#[gpui::test]
fn option_down_asks_for_the_next_alternative(cx: &mut TestAppContext) {
    let mut h = setup(cx, 3);
    press(&mut h.cx, "alt-down");
    assert_eq!(*h.log.borrow(), vec!["next"]);
}

#[gpui::test]
fn option_down_does_nothing_without_alternatives(cx: &mut TestAppContext) {
    let mut h = setup(cx, 1);
    press(&mut h.cx, "alt-down");
    assert!(h.log.borrow().is_empty(), "one suggestion: nothing to cycle");
}

#[gpui::test]
fn a_new_suggestion_is_pending_again(cx: &mut TestAppContext) {
    let mut h = setup(cx, 3);
    press(&mut h.cx, "escape");
    h.host.update(&mut h.cx, |host, cx| {
        host.suggestion = kotlin(&["    return Receipt(invoice.id, rate)", "}"]);
        cx.notify();
    });
    h.cx.run_until_parked();
    press(&mut h.cx, "tab");
    assert_eq!(*h.log.borrow(), vec!["reject", "accept"]);
}
