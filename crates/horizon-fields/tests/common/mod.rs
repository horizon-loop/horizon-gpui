//! A real window root (overlay host, gpui-base keys) on GPUI's test platform holding one control at (20, 20), 300px
//! wide, plus a plain focusable box below it for "focus moves away" cases.

#![allow(dead_code)]

use gpui::{
    AnyView, App, AppContext, Bounds, Context, Entity, FocusHandle, InputEvent, InteractiveElement, IntoElement,
    KeyDownEvent, KeyUpEvent, Keystroke, ParentElement, Point, Render, Styled, TestAppContext, VisualTestContext,
    Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::infra::overlay;
use horizon_core::{ThemeName, ThemeOptions, infra};

pub struct Page {
    pub control: AnyView,
    pub elsewhere: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(div().w(px(300.)).flex().flex_col().child(self.control.clone()))
            .child(div().debug_selector(|| "elsewhere".into()).track_focus(&self.elsewhere).size(px(40.)))
    }
}

pub struct Harness {
    pub page: Entity<Page>,
    pub cx: VisualTestContext,
}

/// Opens a 800×600 window whose page holds the control `build` returns.
pub fn setup<V: Render>(cx: &mut TestAppContext, build: impl FnOnce(&mut Window, &mut App) -> Entity<V>) -> (Harness, Entity<V>) {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let mut page = None;
    let mut control = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let entity = build(window, cx);
            control = Some(entity.clone());
            let elsewhere = cx.focus_handle();
            let view = cx.new(|_| Page { control: entity.into(), elsewhere });
            page = Some(view.clone());
            infra::window_root(view.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    // Focus and blur listeners only fire in an active window (gpui `window.rs` draw, `WindowFocusEvent`); test
    // windows start inactive.
    cx.update(|window, _| window.activate_window());
    draw(&mut cx);
    (Harness { page: page.unwrap(), cx }, control.unwrap())
}

pub fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

pub fn click(cx: &mut VisualTestContext, x: f32, y: f32) {
    cx.simulate_click(point(px(x), px(y)), Default::default());
    draw(cx);
}

pub fn click_at(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_click(at, Default::default());
    draw(cx);
}

/// Key-downs (`simulate_keystrokes`), then a redraw.
pub fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

/// A full key press (down + up): GPUI clicks focused elements on Enter/Space key-up.
pub fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(
            KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    draw(cx);
}

pub fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    draw(cx);
}

pub fn focus(cx: &mut VisualTestContext, handle: &FocusHandle) {
    cx.update(|window, cx| handle.focus(window, cx));
    draw(cx);
}

/// Moves focus to the box below the control (a blur for the control).
pub fn focus_elsewhere(h: &mut Harness) {
    let handle = h.page.read_with(&h.cx, |page, _| page.elsewhere.clone());
    focus(&mut h.cx, &handle);
}

pub fn open_overlays(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| overlay::open_ids(window, cx).len())
}

pub fn is_focused(cx: &mut VisualTestContext, handle: &FocusHandle) -> bool {
    cx.update(|window, _| handle.is_focused(window))
}
