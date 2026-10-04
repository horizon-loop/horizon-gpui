//! SplitPane behaviour: keyboard resize (arrows ±16, Home/End clamp, `fixed = Second` flips the arrows), the value
//! flow (controlled reports the clamped next size and waits for the owner; uncontrolled updates itself and reports),
//! pointer drag along both orientations, clamped, the bare gap, and collapsed (no divider).

use gpui::{
    Context, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
    Window, div, point, prelude::*, px,
};
use horizon_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// One split pane filling an 800 x 600 box at the window origin; records every reported size.
struct Host {
    /// Controlled size; `None` leaves the pane uncontrolled (default size 280, min 160, max 640).
    size: Option<f32>,
    /// The props under test.
    configure: fn(SplitPane) -> SplitPane,
    reports: Rc<RefCell<Vec<f32>>>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let reports = self.reports.clone();
        let pane = SplitPane::new("split")
            .when_some(self.size, |pane, size| pane.size(size))
            .on_size_change(move |size, _, _| reports.borrow_mut().push(size))
            .first(div().child("Explorer"))
            .second(div().child("Editor"));
        div().w(px(800.)).h(px(600.)).child((self.configure)(pane))
    }
}

fn host(
    cx: &mut TestAppContext,
    size: Option<f32>,
    configure: fn(SplitPane) -> SplitPane,
) -> (Rc<RefCell<Vec<f32>>>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let log = reports.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Host { size, configure, reports: log });
    (reports, cx)
}

fn plain(pane: SplitPane) -> SplitPane {
    pane
}

/// Focuses the divider (the only tab stop) and redraws so it registers its key listeners.
fn focus_divider(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

fn reported(reports: &Rc<RefCell<Vec<f32>>>) -> Vec<f32> {
    reports.borrow().clone()
}

/// Presses at `from`, drags to `to` with the left button held, releases there.
fn drag(cx: &mut VisualTestContext, from: (f32, f32), to: (f32, f32)) {
    cx.simulate_mouse_down(point(px(from.0), px(from.1)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(point(px(to.0), px(to.1)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(px(to.0), px(to.1)), MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn arrows_step_16_and_uncontrolled_keeps_its_own_size(cx: &mut TestAppContext) {
    let (reports, cx) = host(cx, None, plain);
    focus_divider(cx);
    cx.simulate_keystrokes("right right down");
    cx.simulate_keystrokes("left up");
    assert_eq!(reported(&reports), vec![296., 312., 328., 312., 296.]);
}

#[gpui::test]
fn home_and_end_clamp_to_min_and_max(cx: &mut TestAppContext) {
    let (reports, cx) = host(cx, None, plain);
    focus_divider(cx);
    cx.simulate_keystrokes("home");
    // Already at min: no change, no report.
    cx.simulate_keystrokes("left home");
    cx.simulate_keystrokes("end");
    // Already at max.
    cx.simulate_keystrokes("right end");
    assert_eq!(reported(&reports), vec![160., 640.]);
}

#[gpui::test]
fn custom_bounds_clamp_the_default_size(cx: &mut TestAppContext) {
    // Default 280 is above max 200: drawn at 200, so the first step down goes from there.
    let (reports, cx) = host(cx, None, |pane| pane.min(100.).max(200.));
    focus_divider(cx);
    cx.simulate_keystrokes("right left home");
    assert_eq!(reported(&reports), vec![184., 100.]);
}

#[gpui::test]
fn fixed_second_flips_the_arrows(cx: &mut TestAppContext) {
    let (reports, cx) = host(cx, None, |pane| pane.fixed(SplitSide::Second));
    focus_divider(cx);
    cx.simulate_keystrokes("right left left");
    assert_eq!(reported(&reports), vec![264., 280., 296.]);
}

#[gpui::test]
fn controlled_reports_the_clamped_next_size_and_waits_for_the_owner(cx: &mut TestAppContext) {
    // 630 + 16 clamps to 640; the owner never applies it, so every press reports from 630 again.
    let (reports, cx) = host(cx, Some(630.), plain);
    focus_divider(cx);
    cx.simulate_keystrokes("right right");
    cx.simulate_keystrokes("left");
    assert_eq!(reported(&reports), vec![640., 640., 614.]);
}

#[gpui::test]
fn controlled_value_outside_the_bounds_is_drawn_clamped(cx: &mut TestAppContext) {
    // 100 draws at min 160: the first step goes from 160.
    let (reports, cx) = host(cx, Some(100.), plain);
    focus_divider(cx);
    cx.simulate_keystrokes("right");
    assert_eq!(reported(&reports), vec![176.]);
}

#[gpui::test]
fn dragging_the_divider_resizes_and_clamps(cx: &mut TestAppContext) {
    // Uncontrolled, 280: the line is at x = 280, the hit area 278..284.
    let (reports, cx) = host(cx, None, plain);
    drag(cx, (281., 300.), (321., 310.));
    assert_eq!(reported(&reports), vec![320.]);
    // The pane kept 320: the line moved, so a drag from the old spot misses it.
    drag(cx, (281., 300.), (400., 300.));
    assert_eq!(reported(&reports), vec![320.]);
    // From the new line, far past the max: clamped to 640.
    drag(cx, (321., 300.), (1200., 300.));
    assert_eq!(reported(&reports), vec![320., 640.]);
}

#[gpui::test]
fn dragging_a_vertical_split_with_the_second_pane_fixed(cx: &mut TestAppContext) {
    // Height 600, second pane 280: the line is at y = 600 - 280 - 1 = 319, the hit area 317..323. Dragging up grows
    // the second pane.
    let (reports, cx) =
        host(cx, None, |pane| pane.orientation(Orientation::Vertical).fixed(SplitSide::Second));
    drag(cx, (400., 320.), (400., 290.));
    assert_eq!(reported(&reports), vec![310.]);
}

#[gpui::test]
fn a_click_on_the_divider_focuses_it_for_the_keyboard(cx: &mut TestAppContext) {
    let (reports, cx) = host(cx, None, plain);
    drag(cx, (281., 300.), (281., 300.));
    cx.simulate_keystrokes("right");
    assert_eq!(reported(&reports), vec![296.]);
}

#[gpui::test]
fn bare_drags_from_the_6px_gap(cx: &mut TestAppContext) {
    // Bare: the gap itself (280..286) is the hit area.
    let (reports, cx) = host(cx, None, |pane| pane.bare(true));
    drag(cx, (277., 300.), (300., 300.));
    assert!(reported(&reports).is_empty());
    drag(cx, (285., 300.), (325., 300.));
    assert_eq!(reported(&reports), vec![320.]);
}

#[gpui::test]
fn collapsed_has_no_divider_to_focus_or_drag(cx: &mut TestAppContext) {
    let (reports, cx) = host(cx, None, |pane| pane.collapsed(true));
    focus_divider(cx);
    cx.simulate_keystrokes("right end");
    drag(cx, (281., 300.), (321., 300.));
    drag(cx, (25., 300.), (65., 300.));
    assert!(reported(&reports).is_empty());
}
