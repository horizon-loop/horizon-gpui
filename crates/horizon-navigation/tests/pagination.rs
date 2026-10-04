//! Pagination, Stepper and Breadcrumbs behaviour: the page row rules, previous / next / page clicks, disabled ends,
//! refocus when Previous or Next disables itself; stepper Back / Next / node clicks; the breadcrumb fold.

mod common;

use common::*;
use gpui::{AppContext, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div, px};
use horizon_navigation::prelude::*;
use horizon_navigation::{PageEntry, hidden_range, page_entries};

use PageEntry::{GapEnd, GapStart, Page};

#[test]
fn page_entries_follow_the_web_rules() {
    assert_eq!(page_entries(2, 4, 1), [Page(1), Page(2), Page(3), Page(4)]);
    assert_eq!(page_entries(3, 12, 1), [Page(1), Page(2), Page(3), Page(4), Page(5), GapEnd, Page(12)]);
    assert_eq!(page_entries(10, 20, 1), [Page(1), GapStart, Page(9), Page(10), Page(11), GapEnd, Page(20)]);
    assert_eq!(page_entries(20, 20, 1), [Page(1), GapStart, Page(16), Page(17), Page(18), Page(19), Page(20)]);
    assert_eq!(
        page_entries(10, 40, 2),
        [Page(1), GapStart, Page(8), Page(9), Page(10), Page(11), Page(12), GapEnd, Page(40)]
    );
    // A gap that would hide one page shows it: page 4 of 12 has no left gap.
    assert_eq!(page_entries(4, 12, 1)[..3], [Page(1), Page(2), Page(3)]);
}

struct PagerHost {
    log: Log,
}

impl Render for PagerHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        div().p(px(20.)).child(
            Pagination::new("pages")
                .default_page(2)
                .page_count(3)
                .on_page_change(move |page, _, _| log.borrow_mut().push(format!("{page}"))),
        )
    }
}

// Geometry: row at (20, 20), 30px controls with 4px gaps: prev 20..50, pages 54..84, 88..118, 122..152, next 156..186.
const PREV: f32 = 35.;
const PAGE_3: f32 = 137.;
const NEXT: f32 = 171.;

#[gpui::test]
fn previous_next_and_pages_change_the_page(cx: &mut TestAppContext) {
    let log = log();
    let host_log = log.clone();
    let mut cx = open(cx, move |_, cx| cx.new(|_| PagerHost { log: host_log }).into());
    click(&mut cx, at(NEXT, 35.));
    // Page 3 is the last: Next is disabled now.
    click(&mut cx, at(NEXT, 35.));
    click(&mut cx, at(PREV, 35.));
    click(&mut cx, at(PREV, 35.));
    click(&mut cx, at(PREV, 35.));
    click(&mut cx, at(PAGE_3, 35.));
    assert_eq!(taken(&log), ["3", "2", "1", "3"]);
}

#[gpui::test]
fn reaching_an_end_moves_focus_to_that_page(cx: &mut TestAppContext) {
    let log = log();
    let host_log = log.clone();
    let mut cx = open(cx, move |_, cx| cx.new(|_| PagerHost { log: host_log }).into());
    // Tab: Previous (enabled on page 2) is the first stop.
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["1"]);
    // Previous disabled itself; focus moved to page 1, so Enter there does nothing and Tab goes on to page 2.
    press(&mut cx, "enter");
    assert!(taken(&log).is_empty());
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["2"]);
}

struct StepperHost {
    log: Log,
}

impl Render for StepperHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (log, finish) = (self.log.clone(), self.log.clone());
        div().w(px(600.)).child(
            Stepper::new("wizard")
                .steps([StepperStep::new("a", "One"), StepperStep::new("b", "Two"), StepperStep::new("c", "Three")])
                .default_current(1)
                .on_current_change(move |i, _, _| log.borrow_mut().push(format!("step:{i}")))
                .on_finish(move |_, _| finish.borrow_mut().push("finish".into())),
        )
    }
}

#[gpui::test]
fn stepper_advances_goes_back_and_finishes(cx: &mut TestAppContext) {
    let log = log();
    let host_log = log.clone();
    let mut cx = open(cx, move |_, cx| cx.new(|_| StepperHost { log: host_log }).into());
    // Tab order: node 1 (done), node 2 (current), Back, Next. Later nodes are inert.
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["step:0"]);
    // On step 0: node 1 (current), Back disabled, Next.
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["step:1"]);
    // Next focus survives re-render (same id): press it again to reach the last step, then Finish.
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["step:2"]);
}

#[gpui::test]
fn stepper_last_step_finishes(cx: &mut TestAppContext) {
    struct Last(Log);
    impl Render for Last {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let finish = self.0.clone();
            div().w(px(600.)).child(
                Stepper::new("wizard")
                    .steps([StepperStep::new("a", "One"), StepperStep::new("b", "Two")])
                    .default_current(1)
                    .on_finish(move |_, _| finish.borrow_mut().push("finish".into())),
            )
        }
    }
    let log = log();
    let host_log = log.clone();
    let mut cx = open(cx, move |_, cx| cx.new(|_| Last(host_log)).into());
    // Stops: node 1, node 2, Back, Finish.
    for _ in 0..4 {
        tab(&mut cx);
    }
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["finish"]);
}

#[test]
fn breadcrumbs_fold_the_middle() {
    assert_eq!(hidden_range(5, 4), Some(1..3));
    assert_eq!(hidden_range(5, 10), None);
    assert_eq!(hidden_range(5, 3), Some(1..4));
    assert_eq!(hidden_range(3, 2), Some(1..2));
}
