//! EditorTabs behaviour: click selects (reported once), arrows move focus without selecting, Enter selects, Delete
//! closes the focused closable tab and moves focus to the next one, pinned tabs never close, the close button closes
//! without selecting, `set_active` is silent.

mod common;

use common::*;
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use horizon_core::components::FileKind;
use horizon_shell::prelude::*;

fn tabs() -> Vec<EditorTab> {
    vec![
        EditorTab::new("invoice", "InvoiceService.kt").kind(FileKind::Kotlin).dirty(true),
        EditorTab::new("rates", "RateTable.kt").kind(FileKind::Kotlin),
        EditorTab::new("json", "rates.json").preview(true),
        EditorTab::new("readme", "README.md").pinned(true),
    ]
}

fn setup(cx: &mut TestAppContext) -> (Log, Entity<EditorTabs>, VisualTestContext) {
    let log = log();
    let (select_log, close_log) = (log.clone(), log.clone());
    let mut strip = None;
    let cx = open(cx, |_, cx| {
        let entity = cx.new(|cx| {
            let weak = cx.entity().downgrade();
            EditorTabs::new("tabs", tabs(), cx)
                .on_active_change(move |id, _, _| select_log.borrow_mut().push(format!("select:{id}")))
                .on_close(move |id, _, cx| {
                    close_log.borrow_mut().push(format!("close:{id}"));
                    let id = id.clone();
                    let _ = weak.update(cx, |strip, cx| {
                        let left: Vec<EditorTab> = strip.tabs().iter().filter(|t| t.id != id).cloned().collect();
                        strip.set_tabs(left, cx);
                    });
                })
        });
        strip = Some(entity.clone());
        entity.into()
    });
    (log, strip.unwrap(), cx)
}

fn active(strip: &Entity<EditorTabs>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| strip.read(cx).active().map(|a| a.to_string()).unwrap_or_default())
}

fn centre(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Point<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is rendered")).center()
}

#[gpui::test]
fn click_selects_once(cx: &mut TestAppContext) {
    let (log, strip, mut cx) = setup(cx);
    assert_eq!(active(&strip, &mut cx), "invoice", "the first tab starts selected");
    let at = centre(&mut cx, "tab-rates");
    click(&mut cx, at);
    assert_eq!(active(&strip, &mut cx), "rates");
    click(&mut cx, at);
    assert_eq!(taken(&log), ["select:rates"], "re-clicking the selected tab reports nothing");
}

#[gpui::test]
fn tab_lands_on_the_selected_tab_and_arrows_move_focus(cx: &mut TestAppContext) {
    let (log, strip, mut cx) = setup(cx);
    tab(&mut cx);
    press(&mut cx, "right");
    press(&mut cx, "right");
    assert_eq!(active(&strip, &mut cx), "invoice", "arrows move focus, not the selection");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["select:json"]);
    press(&mut cx, "end");
    press(&mut cx, "right");
    press(&mut cx, "space");
    assert_eq!(taken(&log), ["select:readme"], "End reaches the last tab and Right clamps there");
}

#[gpui::test]
fn delete_closes_the_focused_tab_and_focus_moves_on(cx: &mut TestAppContext) {
    let (log, strip, mut cx) = setup(cx);
    tab(&mut cx);
    press(&mut cx, "right");
    press(&mut cx, "delete");
    assert_eq!(taken(&log), ["close:rates"]);
    // Focus moved to the next tab: Delete again closes it.
    press(&mut cx, "backspace");
    assert_eq!(taken(&log), ["close:json"]);
    // Now on the pinned README: it never closes.
    press(&mut cx, "delete");
    assert!(taken(&log).is_empty(), "pinned tabs cannot be closed");
    let left: Vec<String> = cx.update(|_, cx| strip.read(cx).tabs().iter().map(|t| t.id.to_string()).collect());
    assert_eq!(left, ["invoice", "readme"]);
}

#[gpui::test]
fn close_button_closes_without_selecting(cx: &mut TestAppContext) {
    let (log, strip, mut cx) = setup(cx);
    let at = centre(&mut cx, "tab-json-close");
    click(&mut cx, at);
    assert_eq!(taken(&log), ["close:json"]);
    assert_eq!(active(&strip, &mut cx), "invoice");
    assert!(cx.debug_bounds("tab-readme-close").is_none(), "pinned tabs have no close button");
}

#[gpui::test]
fn set_active_is_silent(cx: &mut TestAppContext) {
    let (log, strip, mut cx) = setup(cx);
    cx.update(|_, cx| strip.update(cx, |strip, cx| strip.set_active(Some("readme".into()), cx)));
    draw(&mut cx);
    assert_eq!(active(&strip, &mut cx), "readme");
    assert!(taken(&log).is_empty());
}
