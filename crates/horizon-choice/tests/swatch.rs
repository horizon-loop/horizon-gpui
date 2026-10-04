//! ColorSwatchPicker behaviour: click, Space/Enter and arrows (all four, wrapping), Home/End select through
//! `on_change`; the selected swatch is the only tab stop; disabled ignores everything.

mod common;

use common::{click, nothing_focused, press, tab, window};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div};
use horizon_choice::prelude::*;
use horizon_core::components::CatColor;

struct Host {
    value: Option<CatColor>,
    disabled: bool,
    changes: Vec<CatColor>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            ColorSwatchPicker::new("colour")
                .colors([CatColor::Cat1, CatColor::Cat4, CatColor::Cat6, CatColor::Cat8])
                .value(self.value)
                .disabled(self.disabled)
                .on_change(cx.listener(|host, color: &CatColor, _, cx| {
                    host.value = Some(*color);
                    host.changes.push(*color);
                    cx.notify();
                })),
        )
    }
}

fn host(value: Option<CatColor>, disabled: bool) -> impl FnOnce() -> Host {
    move || Host { value, disabled, changes: Vec::new() }
}

/// Swatch `i` centre: 20px swatches 8px apart.
fn swatch(i: usize) -> (f32, f32) {
    (10. + 28. * i as f32, 10.)
}

fn changes(host: &gpui::Entity<Host>, cx: &mut gpui::VisualTestContext) -> Vec<CatColor> {
    host.read_with(cx, |host, _| host.changes.clone())
}

#[gpui::test]
fn clicking_a_swatch_selects_it_once(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some(CatColor::Cat1), false));
    click(cx, swatch(2));
    click(cx, swatch(2));
    click(cx, swatch(3));
    assert_eq!(changes(&host, cx), [CatColor::Cat6, CatColor::Cat8]);
}

#[gpui::test]
fn arrows_move_and_select_from_the_selected_tab_stop(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some(CatColor::Cat8), false));
    tab(cx);
    press(cx, "right");
    press(cx, "down");
    press(cx, "left");
    press(cx, "up");
    press(cx, "end");
    press(cx, "home");
    assert_eq!(
        changes(&host, cx),
        [CatColor::Cat1, CatColor::Cat4, CatColor::Cat1, CatColor::Cat8, CatColor::Cat1]
    );
    // Only one tab stop: Tab cycles back to the same swatch.
    let focused = cx.update(|window, cx| window.focused(cx));
    tab(cx);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
}

#[gpui::test]
fn nothing_selected_makes_the_first_swatch_the_tab_stop(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(None, false));
    tab(cx);
    press(cx, "space");
    assert_eq!(changes(&host, cx), [CatColor::Cat1]);
}

#[gpui::test]
fn disabled_ignores_input_and_takes_no_focus(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some(CatColor::Cat1), true));
    click(cx, swatch(1));
    tab(cx);
    press(cx, "right");
    assert!(changes(&host, cx).is_empty());
    assert!(nothing_focused(cx));
}
