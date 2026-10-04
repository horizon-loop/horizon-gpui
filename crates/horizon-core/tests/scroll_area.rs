//! ScrollArea behaviour: the wheel scrolls the viewport, `max_height` caps the area, and the overlay thumb (shown
//! while the pointer is over the area) drags the content.

use gpui::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, ScrollDelta, ScrollHandle, ScrollWheelEvent,
    Styled, TestAppContext, TouchPhase, VisualTestContext, Window, div, point, px,
};
use horizon_core::prelude::*;

/// A 200px wide area capped at 100px holding 20 rows of 20px (400px of content), at the window origin.
struct Host {
    handle: ScrollHandle,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(
            ScrollArea::new("rows")
                .track_scroll(&self.handle)
                .max_height(100.)
                .children((0..20).map(|row| div().h(px(20.)).child(format!("row {row}")))),
        )
    }
}

fn host(cx: &mut TestAppContext) -> (ScrollHandle, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    let handle = ScrollHandle::new();
    let tracked = handle.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Host { handle: tracked });
    (handle, cx)
}

#[gpui::test]
fn max_height_caps_the_viewport(cx: &mut TestAppContext) {
    let (handle, _cx) = host(cx);
    assert_eq!(handle.bounds().size.height, px(100.));
    assert_eq!(handle.max_offset().y, px(300.));
}

#[gpui::test]
fn the_wheel_scrolls_the_content(cx: &mut TestAppContext) {
    let (handle, cx) = host(cx);
    cx.simulate_event(ScrollWheelEvent {
        position: point(px(50.), px(50.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
    });
    assert_eq!(handle.offset().y, px(-40.));
}

#[gpui::test]
fn dragging_the_thumb_scrolls_the_content(cx: &mut TestAppContext) {
    let (handle, cx) = host(cx);
    // Hover shows the thumbs: a 6px thumb 2px in from the right edge (x 192..198), 21px long from y = 2.
    cx.simulate_mouse_move(point(px(100.), px(50.)), None, Modifiers::none());
    cx.simulate_mouse_down(point(px(195.), px(10.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(point(px(195.), px(50.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(px(195.), px(50.)), MouseButton::Left, Modifiers::none());
    // 40px of a 75px thumb travel over 300px of scroll.
    assert!((f32::from(handle.offset().y) + 160.).abs() < 0.01, "{:?}", handle.offset());
}

#[gpui::test]
fn clicking_the_track_jumps_there(cx: &mut TestAppContext) {
    let (handle, cx) = host(cx);
    cx.simulate_mouse_move(point(px(100.), px(50.)), None, Modifiers::none());
    cx.simulate_click(point(px(195.), px(80.)), Modifiers::none());
    // The thumb centres on y = 80: (80 - 2 - 10.5) / 75 of 300px.
    assert!((f32::from(handle.offset().y) + 270.).abs() < 0.01, "{:?}", handle.offset());
}
