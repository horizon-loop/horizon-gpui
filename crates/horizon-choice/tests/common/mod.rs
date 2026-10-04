//! Helpers shared by the choice behaviour tests (the same shapes as `horizon-core/tests/checkbox.rs`).

#![allow(dead_code)]

use gpui::{
    Entity, InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Render, TestAppContext, VisualTestContext,
    point, px,
};
use horizon_core::{Theme, ThemeName, ThemeOptions};

/// A window showing `view` with the light theme set (no font registration needed).
pub fn window<V: Render + 'static>(
    cx: &mut TestAppContext,
    view: impl FnOnce() -> V + 'static,
) -> (Entity<V>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    cx.add_window_view(move |_, _| view())
}

/// A full key press: GPUI turns Enter/Space into a click on key-up after a key-down on the same focused element
/// (`simulate_keystrokes` sends key-downs only).
pub fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(
            KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }
                .to_platform_input(),
            cx,
        );
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

/// Moves focus to the next tab stop and redraws, so the focused element registers its key listeners.
pub fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
}

pub fn click(cx: &mut VisualTestContext, (x, y): (f32, f32)) {
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
}

pub fn nothing_focused(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.focused(cx).is_none())
}
