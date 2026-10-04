//! ConfirmPopover: the trigger opens it; Cancel closes without confirming; Confirm runs `on_confirm` and closes;
//! Escape and an outside press close; Enter on the focused trigger opens it.

mod common;

use common::*;
use gpui::{
    AppContext, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window, div,
    point, px,
};
use horizon_core::infra::overlay;
use horizon_core::prelude::*;
use horizon_feedback::ConfirmPopover;
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

struct Page {
    log: Log,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (confirm_log, open_log) = (self.log.clone(), self.log.clone());
        div().size_full().p(px(20.)).child(
            ConfirmPopover::new("delete", Button::new("delete-trigger", "Delete branch"), "Delete branch?")
                .description("This can't be undone.")
                .confirm_label("Delete")
                .on_confirm(move |_, _| confirm_log.borrow_mut().push("confirm".into()))
                .on_open_change(move |open, _, _| open_log.borrow_mut().push(format!("open:{open}"))),
        )
    }
}

fn setup(cx: &mut TestAppContext) -> (VisualTestContext, Log) {
    let log: Log = Rc::default();
    let page_log = log.clone();
    let cx = window(cx, move |_, cx| cx.new(|_| Page { log: page_log }).into());
    (cx, log)
}

fn open_count(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| overlay::open_ids(window, cx).len())
}

/// The trigger button sits at the page padding.
const TRIGGER: (f32, f32) = (40., 30.);

#[gpui::test]
fn cancel_confirm_and_escape(cx: &mut TestAppContext) {
    let (mut cx, log) = setup(cx);
    let cx = &mut cx;
    let trigger = point(px(TRIGGER.0), px(TRIGGER.1));

    click(cx, trigger);
    assert_eq!(open_count(cx), 1);
    let cancel = bounds(cx, "hz-confirm-cancel").center();
    click(cx, cancel);
    assert_eq!(open_count(cx), 0);
    assert_eq!(&*log.borrow(), &["open:true", "open:false"], "cancel does not confirm");

    log.borrow_mut().clear();
    click(cx, trigger);
    let ok = bounds(cx, "hz-confirm-ok").center();
    click(cx, ok);
    assert_eq!(open_count(cx), 0);
    assert_eq!(&*log.borrow(), &["open:true", "confirm", "open:false"]);

    log.borrow_mut().clear();
    click(cx, trigger);
    keys(cx, "escape");
    assert_eq!(open_count(cx), 0);
    assert_eq!(&*log.borrow(), &["open:true", "open:false"], "escape closes without confirming");

    // An outside press closes it; a second trigger press toggles it shut.
    click(cx, trigger);
    click(cx, point(px(700.), px(500.)));
    assert_eq!(open_count(cx), 0);
    click(cx, trigger);
    click(cx, trigger);
    assert_eq!(open_count(cx), 0);
    assert!(!log.borrow().iter().any(|e| e == "confirm"), "only the confirm button confirms");
}

#[gpui::test]
fn keyboard_opens_from_the_focused_trigger(cx: &mut TestAppContext) {
    let (mut cx, _log) = setup(cx);
    let cx = &mut cx;
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    keys(cx, "enter");
    // GPUI activates on key-up; `simulate_keystrokes` sends key-down only, so dispatch the release.
    cx.update(|window, cx| {
        let keystroke = gpui::Keystroke::parse("enter").unwrap();
        window.dispatch_event(gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }), cx);
    });
    draw(cx);
    assert_eq!(open_count(cx), 1);
    keys(cx, "escape");
    assert_eq!(open_count(cx), 0);
}

#[gpui::test]
fn opening_focuses_cancel_and_closing_returns_focus_to_the_trigger(cx: &mut TestAppContext) {
    let (mut cx, log) = setup(cx);
    let cx = &mut cx;
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    let trigger = cx.update(|window, cx| window.focused(cx)).expect("the trigger is focused");
    let press = |cx: &mut VisualTestContext, key: &str| {
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        cx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::KeyDown(gpui::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
                cx,
            );
            window.dispatch_event(gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }), cx);
        });
        draw(cx);
    };
    press(cx, "enter");
    assert_eq!(open_count(cx), 1);
    let focused = cx.update(|window, cx| window.focused(cx)).expect("something inside the panel is focused");
    assert_ne!(focused, trigger);
    // Enter now activates Cancel (focused), not Confirm: the popover closes without confirming.
    press(cx, "enter");
    assert_eq!(open_count(cx), 0);
    assert!(!log.borrow().iter().any(|entry| entry == "confirm"), "Cancel had focus: {:?}", log.borrow());
    assert!(cx.update(|window, _| trigger.is_focused(window)), "focus returns to the trigger");
}
