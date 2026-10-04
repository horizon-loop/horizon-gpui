//! Switch behaviour: the controlled value flows through `on_change` (track click, label click, Space and Enter on the
//! focused switch); disabled ignores everything and is not a tab stop.

mod common;

use common::{click, nothing_focused, press, tab, window};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div};
use horizon_choice::prelude::*;

struct Host {
    on: bool,
    disabled: bool,
    changes: Vec<bool>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Switch::new("auto-save").label("Auto-save").checked(self.on).disabled(self.disabled).on_change(
            cx.listener(|host, next: &bool, _, cx| {
                host.on = *next;
                host.changes.push(*next);
                cx.notify();
            }),
        ))
    }
}

/// The md track is 36×20 at the origin; the label starts 8px right of it.
const TRACK: (f32, f32) = (18., 10.);
const LABEL: (f32, f32) = (60., 10.);

#[gpui::test]
fn clicking_the_track_or_the_label_toggles(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, || Host { on: false, disabled: false, changes: Vec::new() });
    click(cx, TRACK);
    click(cx, LABEL);
    click(cx, TRACK);
    assert_eq!(host.read_with(cx, |h, _| h.changes.clone()), [true, false, true]);
}

#[gpui::test]
fn space_and_enter_toggle_the_focused_switch(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, || Host { on: true, disabled: false, changes: Vec::new() });
    tab(cx);
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(host.read_with(cx, |h, _| h.changes.clone()), [false, true]);
}

#[gpui::test]
fn disabled_ignores_input_and_takes_no_focus(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, || Host { on: false, disabled: true, changes: Vec::new() });
    click(cx, TRACK);
    click(cx, LABEL);
    tab(cx);
    press(cx, "space");
    assert!(host.read_with(cx, |h, _| h.changes.is_empty()));
    assert!(nothing_focused(cx));
}
