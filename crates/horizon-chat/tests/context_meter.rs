//! ContextMeter behaviour through a real window root on GPUI's test platform: segment widths follow the tokens
//! (against the limit, or the used total without one), and the compact meter's breakdown card opens above the
//! trigger on hover (400 ms), on keyboard focus, or at first render with `default_open`.

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Pixels,
    Render, Styled, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_chat::prelude::*;
use horizon_core::infra::overlay::{self, OverlayId};
use horizon_core::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::time::Duration;

type RenderFn = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// The page: focused at setup (not a tab stop), so Tab starts from inside the window root like a user's would.
struct Host {
    render: RenderFn,
    focus: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.focus).size_full().p(px(20.)).pt(px(300.)).child((self.render)(window, cx))
    }
}

fn setup(cx: &mut TestAppContext, render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> VisualTestContext {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light).reduced_motion(true), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(600.), px(500.))))),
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

fn open_ids(cx: &mut VisualTestContext) -> Vec<OverlayId> {
    cx.update(|window, cx| overlay::open_ids(window, cx))
}

fn compact() -> AnyElement {
    ContextMeter::new("meter")
        .used(84_200)
        .limit(200_000)
        .breakdown([
            ContextBreakdown::new("Files", 52_000, CatColor::Cat2),
            ContextBreakdown::new("Chat", 32_200, CatColor::Cat3),
        ])
        .compact(true)
        .into_any_element()
}

#[gpui::test]
fn segments_are_the_share_of_the_limit(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| {
        div()
            .w(px(400.))
            .child(
                ContextMeter::new("meter").used(100_000).limit(200_000).breakdown([
                    ContextBreakdown::new("Files", 50_000, CatColor::Cat2),
                    ContextBreakdown::new("Chat", 50_000, CatColor::Cat3),
                ]),
            )
            .into_any_element()
    });
    let (files, chat) = (bounds(&mut cx, "hz-context-segment-Files"), bounds(&mut cx, "hz-context-segment-Chat"));
    assert_eq!(files.size.width, px(100.), "a quarter of the 400px track");
    assert_eq!(chat.left(), files.right() + px(1.), "segments sit 1px apart");
    assert_eq!(files.size.height, px(8.));
}

#[gpui::test]
fn without_a_breakdown_used_is_one_segment(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| {
        div()
            .w(px(400.))
            .flex()
            .flex_col()
            .gap(px(40.))
            .child(ContextMeter::new("limited").used(50_000).limit(200_000))
            .into_any_element()
    });
    assert_eq!(bounds(&mut cx, "hz-context-segment-Used").size.width, px(100.));
}

#[gpui::test]
fn without_a_limit_used_fills_the_track(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| div().w(px(400.)).child(ContextMeter::new("meter").used(31_400)).into_any_element());
    assert_eq!(bounds(&mut cx, "hz-context-segment-Used").size.width, px(400.));
}

#[gpui::test]
fn compact_opens_the_breakdown_above_on_hover(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| compact());
    assert!(cx.debug_bounds("hz-context-meter").is_none(), "compact shows only the ring");
    let trigger = bounds(&mut cx, "hz-context-meter-trigger");
    assert_eq!(trigger.size.height, px(24.));
    cx.simulate_mouse_move(trigger.center(), None, Default::default());
    draw(&mut cx);
    cx.executor().advance_clock(Duration::from_millis(400));
    draw(&mut cx);
    assert_eq!(open_ids(&mut cx).len(), 1, "open after the 400 ms hover delay");
    let meter = bounds(&mut cx, "hz-context-meter");
    assert!(meter.bottom() < trigger.top(), "the breakdown card sits above the trigger");
    assert!(cx.debug_bounds("hz-context-segment-Files").is_some(), "the card shows the breakdown");
}

#[gpui::test]
fn compact_opens_on_keyboard_focus(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| compact());
    // Focus events only fire in an active window (gpui `Window::draw`: an inactive window's focus path is empty).
    // Test platform only: no real window is activated.
    cx.update(|window, _| window.activate_window());
    draw(&mut cx);
    cx.simulate_keystrokes("tab");
    draw(&mut cx);
    cx.executor().advance_clock(Duration::from_millis(400));
    draw(&mut cx);
    assert_eq!(open_ids(&mut cx).len(), 1, "Tab onto the trigger opens the card");
}

#[gpui::test]
fn compact_default_open_shows_the_card_at_first_render(cx: &mut TestAppContext) {
    let mut cx = setup(cx, |_, _| {
        ContextMeter::new("meter").used(84_200).limit(200_000).compact(true).default_open(true).into_any_element()
    });
    assert_eq!(open_ids(&mut cx).len(), 1);
    assert!(cx.debug_bounds("hz-context-meter").is_some());
}
