//! ProblemsList behaviour: the summary, grouping, the tree keys (Down/Up, Left/Right collapse, expand and step
//! between a file and its problems, Enter toggles or opens), the lightbulb reached with Right, clicks, and a flat list.

mod common;

use common::*;
use gpui::{AppContext, Entity, SharedString, TestAppContext, VisualTestContext};
use horizon_shell::prelude::*;
use horizon_shell::summarize;

fn problems() -> Vec<Problem> {
    use Severity::*;
    vec![
        Problem::new("p1", Error, "Cannot find 'lookup'", "InvoiceService.kt", 9).column(26).source("compiler").quick_fix("Import"),
        Problem::new("p2", Warning, "Unused variable", "InvoiceService.kt", 11),
        Problem::new("p3", Error, "Unexpected token", "rates.json", 14),
        Problem::new("p4", Hint, "Redundant qualifier", "RateTable.kt", 44),
    ]
}

fn setup(cx: &mut TestAppContext, grouped: bool) -> (Log, Entity<ProblemsList>, VisualTestContext) {
    let log = log();
    let (open_log, fix_log) = (log.clone(), log.clone());
    let mut list = None;
    let cx = open(cx, |_, cx| {
        let entity = cx.new(|cx| {
            ProblemsList::new("problems", problems(), cx)
                .group_by_file(grouped)
                .on_open(move |p, _, _| open_log.borrow_mut().push(format!("open:{}", p.id)))
                .on_quick_fix(move |p, _, _| fix_log.borrow_mut().push(format!("fix:{}", p.id)))
        });
        list = Some(entity.clone());
        entity.into()
    });
    (log, list.unwrap(), cx)
}

fn rows(list: &Entity<ProblemsList>, cx: &mut VisualTestContext) -> Vec<SharedString> {
    cx.update(|_, cx| list.read(cx).visible_rows())
}

fn current(list: &Entity<ProblemsList>, cx: &mut VisualTestContext) -> Option<SharedString> {
    cx.update(|_, cx| list.read(cx).current_row())
}

#[test]
fn summary_counts_each_severity() {
    assert_eq!(summarize(&problems()), "2 errors · 1 warning · 1 hint");
    assert_eq!(summarize(&[]), "No problems");
}

#[gpui::test]
fn groups_by_file_in_first_appearance_order(cx: &mut TestAppContext) {
    let (_, list, mut cx) = setup(cx, true);
    assert_eq!(
        rows(&list, &mut cx),
        [
            "InvoiceService.kt", "Cannot find 'lookup'", "Unused variable", "rates.json", "Unexpected token", "RateTable.kt",
            "Redundant qualifier"
        ]
    );
}

#[gpui::test]
fn left_and_right_collapse_expand_and_step(cx: &mut TestAppContext) {
    let (log, list, mut cx) = setup(cx, true);
    tab(&mut cx);
    press(&mut cx, "down");
    assert_eq!(current(&list, &mut cx).as_deref(), Some("InvoiceService.kt"));
    press(&mut cx, "left");
    assert!(!cx.update(|_, cx| list.read(cx).is_file_open("InvoiceService.kt")), "Left collapses the file");
    assert_eq!(rows(&list, &mut cx).len(), 5);
    press(&mut cx, "right");
    assert!(cx.update(|_, cx| list.read(cx).is_file_open("InvoiceService.kt")), "Right expands it");
    press(&mut cx, "right");
    assert_eq!(current(&list, &mut cx).as_deref(), Some("Cannot find 'lookup'"), "Right again steps into the group");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["open:p1"]);
    // Right on a problem with a fix reaches the lightbulb: Enter presses it, Escape returns to the row.
    press(&mut cx, "right");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["fix:p1"]);
    press(&mut cx, "escape");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["open:p1"]);
    press(&mut cx, "left");
    assert_eq!(current(&list, &mut cx).as_deref(), Some("InvoiceService.kt"), "Left on a problem steps up to its file");
    press(&mut cx, "end");
    assert_eq!(current(&list, &mut cx).as_deref(), Some("Redundant qualifier"));
    press(&mut cx, "home");
    press(&mut cx, "enter");
    assert_eq!(rows(&list, &mut cx).len(), 5, "Enter on a file toggles it");
}

#[gpui::test]
fn clicks_toggle_files_and_open_problems(cx: &mut TestAppContext) {
    let (log, list, mut cx) = setup(cx, true);
    let file = cx.debug_bounds("row-f:rates.json").expect("file row").center();
    click(&mut cx, file);
    assert!(!cx.update(|_, cx| list.read(cx).is_file_open("rates.json")));
    assert!(cx.debug_bounds("row-p:p3").is_none(), "a collapsed file hides its problems");
    let problem = cx.debug_bounds("row-p:p2").expect("problem row").center();
    click(&mut cx, problem);
    assert_eq!(taken(&log), ["open:p2"]);
}

#[gpui::test]
fn flat_list_has_no_file_rows(cx: &mut TestAppContext) {
    let (_, list, mut cx) = setup(cx, false);
    assert_eq!(rows(&list, &mut cx), ["Cannot find 'lookup'", "Unused variable", "Unexpected token", "Redundant qualifier"]);
    tab(&mut cx);
    press(&mut cx, "down");
    press(&mut cx, "left");
    assert_eq!(rows(&list, &mut cx).len(), 4, "Left does nothing in a flat list");
}

#[gpui::test]
fn a_thousand_problems_build_only_visible_rows(cx: &mut TestAppContext) {
    let (_, list, mut cx) = setup(cx, true);
    let many: Vec<Problem> = (0..1000)
        .map(|i| Problem::new(format!("g{i}"), Severity::Warning, format!("Problem {i}"), format!("File{}.kt", i / 25), i))
        .collect();
    cx.update(|_, cx| list.update(cx, |list, cx| list.set_problems(many, cx)));
    draw(&mut cx);
    assert_eq!(rows(&list, &mut cx).len(), 1040);
    assert!(cx.debug_bounds("row-p:g0").is_some());
    assert!(cx.debug_bounds("row-p:g999").is_none(), "rows far below the viewport are not built");
}
