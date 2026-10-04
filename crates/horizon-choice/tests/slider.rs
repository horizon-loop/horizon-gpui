//! Slider behaviour: pressing the track jumps the nearest thumb there and focuses it, dragging follows the pointer
//! (snapped to the step, clamped to the ends), keys step (arrows, Shift / PageUp / PageDown by ten, Home/End), range
//! thumbs never pass each other, every change is reported once (`on_change` and `SliderEvent::Change`) and commits
//! after a drag or key step; `set_value` reports nothing; disabled ignores everything.

mod common;

use common::{nothing_focused, press, tab};
use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement, Render, Styled, TestAppContext,
    VisualTestContext, Window, div, point, px,
};
use horizon_choice::prelude::*;
use horizon_core::{Theme, ThemeName, ThemeOptions};
use std::cell::RefCell;
use std::rc::Rc;

struct Host {
    slider: Entity<Slider>,
    events: Vec<SliderEvent>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(300.)).child(self.slider.clone())
    }
}

type Changes = Rc<RefCell<Vec<Vec<f32>>>>;

/// A 300px slider, 0..=100 step 1, no readout (the root spans the whole 300px: thumb centres travel 7..293); the
/// host records every `on_change` and every `SliderEvent`.
fn setup<'a>(
    cx: &'a mut TestAppContext,
    values: &'static [f32],
    disabled: bool,
) -> (Entity<Host>, Changes, &'a mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    let changes: Changes = Rc::default();
    let record = changes.clone();
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let slider = cx.new(|cx| {
            Slider::new(cx).min(0.).max(100.).step(1.).show_value(false).value(values.to_vec()).disabled(disabled).on_change(
                move |values, _, _| record.borrow_mut().push(values.to_vec()),
            )
        });
        cx.subscribe(&slider, |host: &mut Host, _, event: &SliderEvent, _| host.events.push(event.clone())).detach();
        Host { slider, events: Vec::new() }
    });
    cx.run_until_parked();
    (host, changes, cx)
}

/// The window x of `value` (0..=100).
fn x(value: f32) -> f32 {
    7. + 286. * value / 100.
}

const Y: f32 = 8.;

fn values(host: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<f32> {
    host.read_with(cx, |host, cx| host.slider.read(cx).values().to_vec())
}

fn drag(cx: &mut VisualTestContext, from: f32, to: &[f32]) {
    cx.simulate_mouse_down(point(px(from), px(Y)), MouseButton::Left, Modifiers::none());
    for &x in to {
        cx.simulate_mouse_move(point(px(x), px(Y)), MouseButton::Left, Modifiers::none());
    }
    let last = *to.last().unwrap_or(&from);
    cx.simulate_mouse_up(point(px(last), px(Y)), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn pressing_the_track_jumps_and_dragging_follows(cx: &mut TestAppContext) {
    let (host, changes, cx) = setup(cx, &[20.], false);
    drag(cx, x(50.), &[x(60.), x(75.), x(130.)]);
    assert_eq!(values(&host, cx), [100.]);
    assert_eq!(*changes.borrow(), [vec![50.], vec![60.], vec![75.], vec![100.]]);
    let events = host.read_with(cx, |host, _| host.events.clone());
    assert_eq!(events.last(), Some(&SliderEvent::Commit(vec![100.])), "the drag commits on release");
    assert!(!nothing_focused(cx), "the pressed thumb takes focus");
}

#[gpui::test]
fn keys_step_and_jump(cx: &mut TestAppContext) {
    let (host, changes, cx) = setup(cx, &[50.], false);
    tab(cx);
    press(cx, "right");
    press(cx, "up");
    press(cx, "shift-right");
    press(cx, "pagedown");
    press(cx, "left");
    press(cx, "end");
    press(cx, "end");
    press(cx, "home");
    assert_eq!(values(&host, cx), [0.]);
    assert_eq!(
        *changes.borrow(),
        [vec![51.], vec![52.], vec![62.], vec![52.], vec![51.], vec![100.], vec![0.]],
        "End at the end reports nothing"
    );
}

#[gpui::test]
fn range_thumbs_move_by_nearness_and_never_pass(cx: &mut TestAppContext) {
    let (host, _, cx) = setup(cx, &[20., 80.], false);
    drag(cx, x(70.), &[x(10.)]);
    assert_eq!(values(&host, cx), [20., 20.], "the end thumb stops at the start thumb");
    drag(cx, x(30.), &[x(40.)]);
    assert_eq!(values(&host, cx), [20., 40.], "a tie goes to the thumb on the side of the press");
    // Keyboard: the first thumb cannot pass the second.
    tab(cx);
    press(cx, "end");
    assert_eq!(values(&host, cx), [40., 40.]);
}

#[gpui::test]
fn set_value_reports_nothing(cx: &mut TestAppContext) {
    let (host, changes, cx) = setup(cx, &[10.], false);
    let slider = host.read_with(cx, |host, _| host.slider.clone());
    slider.update(cx, |slider, cx| slider.set_value([30.], cx));
    assert_eq!(values(&host, cx), [30.]);
    assert!(changes.borrow().is_empty());
    assert!(host.read_with(cx, |host, _| host.events.is_empty()));
}

#[gpui::test]
fn disabled_ignores_pointer_and_keys(cx: &mut TestAppContext) {
    let (host, changes, cx) = setup(cx, &[10.], true);
    drag(cx, x(50.), &[x(70.)]);
    tab(cx);
    press(cx, "right");
    assert_eq!(values(&host, cx), [10.]);
    assert!(changes.borrow().is_empty());
    assert!(nothing_focused(cx));
}
