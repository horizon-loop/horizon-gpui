//! RadioGroup / Radio behaviour: the controlled value flows through `on_change` (radio or label click, Space/Enter on
//! the focused radio, arrows along the orientation, Home/End), the selected radio is the only tab stop, disabled
//! radios are skipped and never selected, a standalone radio reports `on_select`.

mod common;

use common::{click, nothing_focused, press, tab, window};
use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext, Window, div};
use horizon_choice::prelude::*;
use horizon_core::components::Orientation;

struct Host {
    value: Option<SharedString>,
    orientation: Orientation,
    disabled: bool,
    changes: Vec<SharedString>,
}

impl Render for Host {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            RadioGroup::new("endings")
                .value(self.value.clone())
                .orientation(self.orientation)
                .disabled(self.disabled)
                .children([
                    Radio::new("lf").label("LF"),
                    Radio::new("crlf").label("CRLF").disabled(true),
                    Radio::new("cr").label("CR").description("Rarely used"),
                ])
                .on_change(cx.listener(|host, value: &SharedString, _, cx| {
                    host.value = Some(value.clone());
                    host.changes.push(value.clone());
                    cx.notify();
                })),
        )
    }
}

fn host(value: Option<&'static str>, orientation: Orientation, disabled: bool) -> impl FnOnce() -> Host {
    move || Host { value: value.map(Into::into), orientation, disabled, changes: Vec::new() }
}

/// Vertical rows: 20px text lines 12px apart, the radio 16px at x 0..16, 1px below the row top.
const LF: (f32, f32) = (8., 9.);
const CRLF: (f32, f32) = (8., 41.);
const CR: (f32, f32) = (8., 73.);
const CR_LABEL: (f32, f32) = (40., 74.);

fn changes(host: &gpui::Entity<Host>, cx: &mut gpui::VisualTestContext) -> Vec<SharedString> {
    host.read_with(cx, |host, _| host.changes.clone())
}

#[gpui::test]
fn clicking_a_radio_or_its_label_selects_it_once(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some("lf"), Orientation::Vertical, false));
    click(cx, CR_LABEL);
    click(cx, CR);
    click(cx, LF);
    assert_eq!(changes(&host, cx), ["cr", "lf"], "clicking the selected radio reports nothing");
}

#[gpui::test]
fn disabled_radios_ignore_clicks(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some("lf"), Orientation::Vertical, false));
    click(cx, CRLF);
    assert!(changes(&host, cx).is_empty());
}

#[gpui::test]
fn the_selected_radio_is_the_only_tab_stop_and_arrows_select(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some("cr"), Orientation::Vertical, false));
    tab(cx);
    // Tab lands on the selected radio: Space on it reports nothing (already selected).
    press(cx, "space");
    assert!(changes(&host, cx).is_empty());
    // The group has one tab stop: Tab cycles back to the same radio.
    let focused = cx.update(|window, cx| window.focused(cx));
    assert!(focused.is_some());
    tab(cx);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
    // Down wraps from the last to the first; Down again skips the disabled CRLF.
    press(cx, "down");
    press(cx, "down");
    assert_eq!(changes(&host, cx), ["lf", "cr"]);
    press(cx, "up");
    press(cx, "end");
    press(cx, "home");
    assert_eq!(changes(&host, cx), ["lf", "cr", "lf", "cr", "lf"]);
}

#[gpui::test]
fn horizontal_groups_answer_left_and_right_only(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some("lf"), Orientation::Horizontal, false));
    tab(cx);
    press(cx, "down");
    assert!(changes(&host, cx).is_empty(), "Down does nothing in a horizontal group");
    press(cx, "right");
    press(cx, "left");
    assert_eq!(changes(&host, cx), ["cr", "lf"]);
}

#[gpui::test]
fn nothing_selected_makes_the_first_enabled_radio_the_tab_stop(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(None, Orientation::Vertical, false));
    tab(cx);
    press(cx, "enter");
    assert_eq!(changes(&host, cx), ["lf"]);
}

#[gpui::test]
fn a_disabled_group_takes_no_focus_and_no_input(cx: &mut TestAppContext) {
    let (host, cx) = window(cx, host(Some("lf"), Orientation::Vertical, true));
    click(cx, CR);
    tab(cx);
    press(cx, "down");
    assert!(changes(&host, cx).is_empty());
    assert!(nothing_focused(cx));
}

struct Single {
    checked: bool,
    selects: usize,
}

impl Render for Single {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        div().size_full().child(Radio::new("merge").label("Merge").checked(self.checked).on_select(move |_, cx| {
            this.update(cx, |this, cx| {
                this.checked = true;
                this.selects += 1;
                cx.notify();
            })
            .ok();
        }))
    }
}

#[gpui::test]
fn a_standalone_radio_selects_once(cx: &mut TestAppContext) {
    let (single, cx) = window(cx, || Single { checked: false, selects: 0 });
    click(cx, LF);
    click(cx, LF);
    tab(cx);
    press(cx, "space");
    assert_eq!(single.read_with(cx, |s, _| (s.checked, s.selects)), (true, 1));
}
