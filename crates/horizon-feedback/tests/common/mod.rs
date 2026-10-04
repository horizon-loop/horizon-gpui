//! Shared harness: a real window root (overlay host, theme) on GPUI's test platform.

#![allow(dead_code)]

use gpui::{
    AnyView, Bounds, Modifiers, Point, TestAppContext, VisualTestContext, WindowBounds, WindowOptions, point, px, size,
};
use horizon_core::{ThemeName, ThemeOptions, infra};

/// Opens an 800×600 window whose content is the view `build` returns.
pub fn window(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut gpui::Window, &mut gpui::App) -> AnyView + 'static,
) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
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
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

pub fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted"))
}

pub fn click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    draw(cx);
}

pub fn hover(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
}

pub fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

/// Advances the test clock (timers fire) and redraws.
pub fn advance(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(std::time::Duration::from_millis(ms));
    draw(cx);
}
