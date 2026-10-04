//! Shared harness: a real window root (overlay host, Tab cycling) on GPUI's test platform, reduced motion so
//! disclosures and indicators settle in one frame.

#![allow(dead_code)]

use gpui::{
    AnyView, Bounds, InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, Point, TestAppContext, VisualTestContext, WindowBounds,
    WindowOptions, point, px, size,
};
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::cell::RefCell;
use std::rc::Rc;

pub type Log = Rc<RefCell<Vec<String>>>;

pub fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

/// Opens an 800×600 window whose content is built by `build`.
pub fn open(cx: &mut TestAppContext, build: impl FnOnce(&mut gpui::Window, &mut gpui::App) -> AnyView) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light).reduced_motion(true), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let content = build(window, cx);
            infra::window_root(content, window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    cx
}

pub fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

/// A full key press (key-down + key-up): GPUI turns Enter/Space into a click on key-up.
pub fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    draw(cx);
}

/// Moves focus to the next tab stop and redraws.
pub fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
}

pub fn click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_click(at, Default::default());
    draw(cx);
}

pub fn at(x: f32, y: f32) -> Point<gpui::Pixels> {
    point(px(x), px(y))
}

pub fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}
