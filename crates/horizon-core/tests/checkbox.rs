//! Checkbox behaviour: the controlled value flows through `on_change` (box click, label click, Space and Enter on the
//! focused row), indeterminate becomes checked, disabled ignores everything and is not a tab stop.

use gpui::{
    Context, Entity, InputEvent, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, point, px,
};
use horizon_core::prelude::*;

/// One controlled checkbox at the window origin: the host owns the value and records every change.
struct Host {
    checked: CheckedState,
    disabled: bool,
    tab_stop: bool,
    changes: Vec<CheckedState>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            Checkbox::new("format")
                .checked(self.checked)
                .label("Format on save")
                .description("Runs the formatter before every commit")
                .disabled(self.disabled)
                .tab_stop(self.tab_stop)
                .on_change(cx.listener(|host, next: &CheckedState, _, cx| {
                    host.checked = *next;
                    host.changes.push(*next);
                    cx.notify();
                })),
        )
    }
}

/// A full key press: GPUI turns Enter/Space into a click on key-up after a key-down on the same focused element
/// (`simulate_keystrokes` sends key-downs only).
fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

/// Moves focus to the next tab stop and redraws, so the focused element registers its key listeners.
fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

fn host(cx: &mut TestAppContext, checked: CheckedState, disabled: bool) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    cx.add_window_view(move |_, _| Host { checked, disabled, tab_stop: true, changes: Vec::new() })
}

fn changes(host: &Entity<Host>, cx: &mut VisualTestContext) -> Vec<CheckedState> {
    host.read_with(cx, |host, _| host.changes.clone())
}

/// The box: 16px, 1px below the row top.
const BOX: (f32, f32) = (8., 9.);
/// The label, right of the box and the 8px gap.
const LABEL: (f32, f32) = (60., 10.);

fn click(cx: &mut VisualTestContext, (x, y): (f32, f32)) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
}

#[gpui::test]
fn clicking_the_box_toggles_through_on_change(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, CheckedState::Unchecked, false);
    click(cx, BOX);
    click(cx, BOX);
    assert_eq!(changes(&host, cx), [CheckedState::Checked, CheckedState::Unchecked]);
}

#[gpui::test]
fn clicking_the_label_toggles(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, CheckedState::Checked, false);
    click(cx, LABEL);
    assert_eq!(changes(&host, cx), [CheckedState::Unchecked]);
}

#[gpui::test]
fn space_and_enter_toggle_the_focused_checkbox(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, CheckedState::Unchecked, false);
    tab(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()), "the checkbox is a tab stop");
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(changes(&host, cx), [CheckedState::Checked, CheckedState::Unchecked]);
}

#[gpui::test]
fn indeterminate_becomes_checked(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, CheckedState::Indeterminate, false);
    click(cx, BOX);
    assert_eq!(changes(&host, cx), [CheckedState::Checked]);
    assert_eq!(CheckedState::from(true), CheckedState::Checked);
    assert_eq!(CheckedState::from(false), CheckedState::Unchecked);
}

#[gpui::test]
fn disabled_ignores_clicks_and_keys_and_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, CheckedState::Unchecked, true);
    click(cx, BOX);
    click(cx, LABEL);
    tab(cx);
    press(cx, "space");
    press(cx, "enter");
    assert!(changes(&host, cx).is_empty());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()), "a disabled checkbox takes no focus");
}

#[gpui::test]
fn tab_stop_false_is_clickable_but_not_in_the_tab_order(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, CheckedState::Unchecked, false);
    host.update(cx, |host, cx| {
        host.tab_stop = false;
        cx.notify();
    });
    cx.run_until_parked();
    tab(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()), "not a tab stop");
    click(cx, BOX);
    assert_eq!(changes(&host, cx), [CheckedState::Checked]);
}
