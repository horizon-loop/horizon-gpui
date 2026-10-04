//! Button behaviour: pointer and keyboard activation, disabled and loading ignore activation, disabled is not a tab
//! stop. The reference test file for stateless components (`skills/horizon-gpui/references/components.md`).

use gpui::{
    Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement, Render, Styled, TestAppContext, VisualTestContext,
    Window, div, point, px, InputEvent,
};
use horizon_core::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// One button at the window origin; counts activations.
struct Host {
    clicks: Rc<Cell<usize>>,
    disabled: bool,
    loading: bool,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.clicks.clone();
        div().size_full().child(
            Button::new("save", "Save")
                .disabled(self.disabled)
                .loading(self.loading)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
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

fn host(cx: &mut TestAppContext, disabled: bool, loading: bool) -> (Rc<Cell<usize>>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Host { clicks: counter, disabled, loading });
    (clicks, cx)
}

#[gpui::test]
fn click_activates_once(cx: &mut TestAppContext) {
    let (clicks, cx) = host(cx, false, false);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn enter_and_space_activate_the_focused_button(cx: &mut TestAppContext) {
    let (clicks, cx) = host(cx, false, false);
    tab(cx);
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(clicks.get(), 2);
}

#[gpui::test]
fn disabled_ignores_clicks_and_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let (clicks, cx) = host(cx, true, false);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    tab(cx);
    press(cx, "enter");
    assert_eq!(clicks.get(), 0);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()), "a disabled button takes no focus");
}

#[gpui::test]
fn loading_ignores_activation_but_stays_focusable(cx: &mut TestAppContext) {
    let (clicks, cx) = host(cx, false, true);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    tab(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()), "a loading button keeps its tab stop");
    press(cx, "enter");
    assert_eq!(clicks.get(), 0);
}

#[gpui::test]
fn theme_glass_switch_keeps_the_theme_and_makes_window_fills_translucent(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Dark)));
        assert!(!cx.theme().glass);
        assert_eq!(cx.theme().color.window.a, 1.);
        Theme::set_glass(true, cx);
        let theme = cx.theme();
        assert!(theme.glass && theme.name == ThemeName::Dark);
        assert!(theme.color.window.a < 1. && theme.color.window.a >= 0.8);
        assert!(theme.color.chrome.a < 1.);
        // Content surfaces stay opaque.
        assert_eq!(theme.color.surface.a, 1.);
        Theme::set(ThemeName::Light, cx);
        assert!(cx.theme().glass, "switching light/dark keeps glass");
    });
}
