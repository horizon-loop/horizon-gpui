//! Tabs behaviour: Tab lands on the active tab only, arrow keys move and select (skipping disabled tabs, wrapping),
//! Home/End, Delete closes a closable tab, clicks select, controlled tabs wait for their owner.

mod common;

use common::*;
use gpui::{AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext, Window, div, px};
use horizon_navigation::prelude::*;
use horizon_navigation::next_enabled;

struct Host {
    log: Log,
    /// `Some`: controlled by this host.
    value: Option<SharedString>,
    /// Controlled hosts accept changes when true.
    follow: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        let close_log = self.log.clone();
        let tabs = Tabs::new("tabs")
            .items([
                TabItem::new("overview", "Overview"),
                TabItem::new("changes", "Changes").count(12),
                TabItem::new("archived", "Archived").disabled(true),
                TabItem::new("files", "Files").closable(true),
            ])
            .default_value("changes")
            .panels([
                TabPanel::new("overview").child(div().debug_selector(|| "panel-overview".into()).child("Overview")),
                TabPanel::new("changes").child(div().debug_selector(|| "panel-changes".into()).child("Changes")),
                TabPanel::new("files").child(div().debug_selector(|| "panel-files".into()).child("Files")),
            ])
            .on_value_change(cx.listener(move |this, value: &SharedString, _, cx| {
                log.borrow_mut().push(format!("select:{value}"));
                if this.follow && this.value.is_some() {
                    this.value = Some(value.clone());
                    cx.notify();
                }
            }))
            .on_close(move |value, _, _| close_log.borrow_mut().push(format!("close:{value}")));
        let tabs = match &self.value {
            Some(value) => tabs.value(value.clone()),
            None => tabs,
        };
        div().p(px(20.)).child(tabs)
    }
}

fn host(cx: &mut TestAppContext, value: Option<&str>, follow: bool) -> (Log, gpui::VisualTestContext) {
    let log = log();
    let host_log = log.clone();
    let value = value.map(SharedString::from);
    let cx = open(cx, move |_, cx| cx.new(|_| Host { log: host_log, value, follow }).into());
    (log, cx)
}

#[gpui::test]
fn tab_focuses_the_active_tab_and_arrows_select_skipping_disabled(cx: &mut TestAppContext) {
    let (log, mut cx) = host(cx, None, false);
    tab(&mut cx);
    // Right from "changes" skips the disabled "archived" tab.
    press(&mut cx, "right");
    assert_eq!(taken(&log), ["select:files"]);
    assert!(cx.debug_bounds("panel-files").is_some(), "uncontrolled tabs select on arrow keys");
    // Right wraps to the first tab; Left wraps back.
    press(&mut cx, "right");
    assert_eq!(taken(&log), ["select:overview"]);
    press(&mut cx, "left");
    assert_eq!(taken(&log), ["select:files"]);
    press(&mut cx, "home");
    press(&mut cx, "end");
    assert_eq!(taken(&log), ["select:overview", "select:files"]);
}

#[gpui::test]
fn only_the_active_tab_is_a_tab_stop(cx: &mut TestAppContext) {
    let (log, mut cx) = host(cx, None, false);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert!(taken(&log).is_empty(), "Enter on the active tab selects nothing new");
    // A second Tab leaves the tab list (nothing else focusable here wraps back to the same tab).
    tab(&mut cx);
    press(&mut cx, "right");
    assert_eq!(taken(&log), ["select:files"], "focus stayed on the one tab stop");
}

#[gpui::test]
fn delete_closes_the_focused_closable_tab(cx: &mut TestAppContext) {
    let (log, mut cx) = host(cx, None, false);
    tab(&mut cx);
    press(&mut cx, "delete");
    assert!(taken(&log).is_empty(), "\"changes\" is not closable");
    press(&mut cx, "end");
    taken(&log);
    press(&mut cx, "backspace");
    assert_eq!(taken(&log), ["close:files"]);
}

#[gpui::test]
fn clicking_a_tab_selects_it(cx: &mut TestAppContext) {
    let (log, mut cx) = host(cx, None, false);
    // Pill list at (20, 20): 3px well padding, the first trigger starts at x = 23 and is 28px tall.
    click(&mut cx, at(40., 37.));
    assert_eq!(taken(&log), ["select:overview"]);
}

#[gpui::test]
fn controlled_tabs_move_only_when_the_owner_follows(cx: &mut TestAppContext) {
    let (log, mut cx) = host(cx, Some("overview"), false);
    tab(&mut cx);
    press(&mut cx, "right");
    assert_eq!(taken(&log), ["select:changes"]);
    // The owner ignored it: "overview" stays selected, but focus moved to "changes" (roving focus, as Radix), so the
    // next Right asks for "files" (skipping the disabled tab).
    press(&mut cx, "right");
    assert_eq!(taken(&log), ["select:files"]);
    assert!(cx.debug_bounds("panel-overview").is_some(), "the owner's value still shows");
    assert!(cx.debug_bounds("panel-files").is_none());
}

#[gpui::test]
fn controlled_tabs_follow_their_owner(cx: &mut TestAppContext) {
    let (log, mut cx) = host(cx, Some("overview"), true);
    tab(&mut cx);
    press(&mut cx, "right");
    assert_eq!(taken(&log), ["select:changes"]);
    assert!(cx.debug_bounds("panel-changes").is_some() && cx.debug_bounds("panel-overview").is_none());
}

#[test]
fn next_enabled_wraps_and_skips() {
    let disabled = [false, true, false];
    assert_eq!(next_enabled(&disabled, 0, "right"), Some(2));
    assert_eq!(next_enabled(&disabled, 2, "right"), Some(0));
    assert_eq!(next_enabled(&disabled, 0, "left"), Some(2));
    assert_eq!(next_enabled(&disabled, 2, "home"), Some(0));
    assert_eq!(next_enabled(&[true, false, true], 1, "end"), Some(1));
}
