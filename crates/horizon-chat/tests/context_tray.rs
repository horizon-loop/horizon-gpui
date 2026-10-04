//! ContextTray behaviour through a real window root on GPUI's test platform: remove and pin report the item id and
//! the next pinned state (pointer and keyboard), the row stays on one line and the grid wraps.

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, FocusHandle, InputEvent, InteractiveElement, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement, Pixels, Render, ScrollDelta, ScrollWheelEvent,
    Styled, TestAppContext, TouchPhase, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_chat::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

type RenderFn = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// The page: focused at setup (not a tab stop), so Tab starts from inside the window root like a user's would.
struct Host {
    render: RenderFn,
    focus: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).size_full().p(px(20.)).child((self.render)(window, cx))
    }
}

fn setup(cx: &mut TestAppContext, render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light).reduced_motion(true), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(560.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let host = cx.new(|_| Host { render: Box::new(render), focus });
            infra::window_root(host.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    cx
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted"))
}

/// Key down and up: GPUI activates a focused element's `on_click` on key-up.
fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(
            KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }
                .to_platform_input(),
            cx,
        );
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    draw(cx);
}

fn items(prefix: &str) -> Vec<ContextItem> {
    vec![
        ContextItem::new(format!("{prefix}1"), ContextKind::File, "RateTable.kt").detail("billing/").tokens(1200).pinned(true),
        ContextItem::new(format!("{prefix}2"), ContextKind::Selection, "InvoiceService.kt:41-52").tokens(340),
        ContextItem::new(format!("{prefix}3"), ContextKind::Symbol, "RateTable.lookup").detail("function"),
    ]
}

fn logging_tray(log: &Log) -> ContextTray {
    let (remove, pin) = (log.clone(), log.clone());
    ContextTray::new("tray", items("c"))
        .on_remove(move |id, _, _| remove.borrow_mut().push(format!("remove:{id}")))
        .on_pin_change(move |id, pinned, _, _| pin.borrow_mut().push(format!("pin:{id}:{pinned}")))
}

#[gpui::test]
fn remove_reports_the_item_id(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let tray_log = log.clone();
    let mut cx = setup(cx, move |_, _| logging_tray(&tray_log).into_any_element());
    let remove = bounds(&mut cx, "hz-context-remove-c2").center();
    cx.simulate_click(remove, Default::default());
    draw(&mut cx);
    assert_eq!(*log.borrow(), ["remove:c2"]);
}

#[gpui::test]
fn pin_reports_the_next_pinned_state(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let tray_log = log.clone();
    let mut cx = setup(cx, move |_, _| logging_tray(&tray_log).into_any_element());
    let pinned = bounds(&mut cx, "hz-context-pin-c1").center();
    cx.simulate_click(pinned, Default::default());
    draw(&mut cx);
    let unpinned = bounds(&mut cx, "hz-context-pin-c2").center();
    cx.simulate_click(unpinned, Default::default());
    draw(&mut cx);
    assert_eq!(*log.borrow(), ["pin:c1:false", "pin:c2:true"]);
}

#[gpui::test]
fn keyboard_reaches_pin_and_remove(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let tray_log = log.clone();
    let mut cx = setup(cx, move |_, _| logging_tray(&tray_log).into_any_element());
    cx.simulate_keystrokes("tab");
    draw(&mut cx);
    press(&mut cx, "enter");
    cx.simulate_keystrokes("tab");
    draw(&mut cx);
    press(&mut cx, "space");
    assert_eq!(*log.borrow(), ["pin:c1:false", "remove:c1"], "Tab visits the first card's pin, then its remove");
}

#[gpui::test]
fn row_stays_on_one_line_and_grid_wraps(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| {
        div()
            .w(px(460.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(ContextTray::new("row", items("r")))
            .child(ContextTray::new("grid", items("g")).layout(ContextTrayLayout::Grid))
            .into_any_element()
    });
    let (r1, r2, r3) =
        (bounds(&mut cx, "hz-context-card-r1"), bounds(&mut cx, "hz-context-card-r2"), bounds(&mut cx, "hz-context-card-r3"));
    assert_eq!(r1.size.width, px(200.), "cards are 200px wide");
    assert_eq!(r3.top(), r1.top(), "the row keeps every card on one line");
    assert_eq!(r3.left(), r2.right() + px(8.), "8px apart, past the row's width (it scrolls)");

    let (g1, g2, g3) =
        (bounds(&mut cx, "hz-context-card-g1"), bounds(&mut cx, "hz-context-card-g2"), bounds(&mut cx, "hz-context-card-g3"));
    assert_eq!(g2.top(), g1.top());
    assert_eq!(g3.left(), g1.left(), "the third card wraps to the next line in a 460px grid");
    assert_eq!(g3.top(), g1.bottom() + px(8.));
}

#[gpui::test]
fn row_scrolls_sideways_only_on_a_horizontal_wheel(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| div().w(px(460.)).child(ContextTray::new("row", items("r"))).into_any_element());
    let start = bounds(&mut cx, "hz-context-card-r1");
    let wheel = |cx: &mut VisualTestContext, delta: gpui::Point<Pixels>| {
        cx.simulate_event(ScrollWheelEvent {
            position: start.center(),
            delta: ScrollDelta::Pixels(delta),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
        });
        draw(cx);
    };
    wheel(&mut cx, point(px(0.), px(-60.)));
    assert_eq!(bounds(&mut cx, "hz-context-card-r1"), start, "a vertical wheel leaves the row for the page");
    wheel(&mut cx, point(px(-60.), px(0.)));
    assert_eq!(bounds(&mut cx, "hz-context-card-r1").left(), start.left() - px(60.), "a horizontal wheel scrolls it");
}
