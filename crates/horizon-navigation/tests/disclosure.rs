//! Accordion and Collapsible behaviour: single keeps at most one item open (and closes it on a second press),
//! multiple toggles independently, arrow keys move between headers, Enter/Space toggle, controlled values wait for
//! their owner, and closed content is not rendered.

mod common;

use common::*;
use gpui::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    Window, div, px,
};
use horizon_navigation::prelude::*;
use horizon_navigation::toggle_value;

struct AccordionHost {
    log: Log,
    kind: AccordionType,
    controlled: Option<Vec<SharedString>>,
}

fn content(name: &'static str) -> impl IntoElement {
    div().debug_selector(move || format!("content-{name}")).h(px(30.)).child(name)
}

impl Render for AccordionHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        let accordion = Accordion::new("acc")
            .kind(self.kind)
            .items([
                AccordionItem::new("a", "Alpha").content(content("a")),
                AccordionItem::new("b", "Beta").content(content("b")),
                AccordionItem::new("c", "Gamma").content(content("c")),
            ])
            .on_value_change(move |open, _, _| {
                log.borrow_mut().push(open.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","))
            });
        let accordion = match &self.controlled {
            Some(value) => accordion.value(value.clone()),
            None => accordion,
        };
        div().w(px(400.)).child(accordion)
    }
}

fn accordion(cx: &mut TestAppContext, kind: AccordionType, controlled: Option<Vec<&str>>) -> (Log, gpui::VisualTestContext) {
    let log = log();
    let host_log = log.clone();
    let controlled = controlled.map(|v| v.into_iter().map(SharedString::from).collect());
    let cx = open(cx, move |_, cx| cx.new(|_| AccordionHost { log: host_log, kind, controlled }).into());
    (log, cx)
}

fn shown(cx: &mut gpui::VisualTestContext, name: &str) -> bool {
    let selector = match name {
        "a" => "content-a",
        "b" => "content-b",
        "c" => "content-c",
        "body" => "content-body",
        other => panic!("unknown content {other}"),
    };
    cx.debug_bounds(selector).is_some()
}

/// Header `i` (0-based) with every item closed: 40px headers from the top.
fn header(i: usize) -> gpui::Point<gpui::Pixels> {
    at(100., 20. + 40. * i as f32)
}

#[gpui::test]
fn single_keeps_one_open_and_closes_on_second_press(cx: &mut TestAppContext) {
    let (log, mut cx) = accordion(cx, AccordionType::Single, None);
    click(&mut cx, header(0));
    assert!(shown(&mut cx, "a"));
    // Beta's header moved down by Alpha's content (30px).
    click(&mut cx, at(100., 20. + 40. + 30.));
    assert!(!shown(&mut cx, "a") && shown(&mut cx, "b"));
    click(&mut cx, header(1));
    assert!(!shown(&mut cx, "b"), "a second press closes the open item (collapsible)");
    assert_eq!(taken(&log), ["a", "b", ""]);
}

#[gpui::test]
fn multiple_toggles_each_independently(cx: &mut TestAppContext) {
    let (log, mut cx) = accordion(cx, AccordionType::Multiple, None);
    click(&mut cx, header(0));
    click(&mut cx, at(100., 20. + 40. * 2. + 30.));
    assert!(shown(&mut cx, "a") && shown(&mut cx, "c") && !shown(&mut cx, "b"));
    click(&mut cx, header(0));
    assert!(!shown(&mut cx, "a") && shown(&mut cx, "c"));
    assert_eq!(taken(&log), ["a", "a,c", "c"]);
}

#[gpui::test]
fn arrow_keys_move_between_headers_and_enter_toggles(cx: &mut TestAppContext) {
    let (log, mut cx) = accordion(cx, AccordionType::Multiple, None);
    tab(&mut cx);
    press(&mut cx, "down");
    press(&mut cx, "enter");
    assert!(shown(&mut cx, "b"));
    press(&mut cx, "up");
    press(&mut cx, "up"); // wraps to the last header
    press(&mut cx, "space");
    assert!(shown(&mut cx, "c"));
    press(&mut cx, "home");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["b", "b,c", "b,c,a"]);
}

#[gpui::test]
fn controlled_accordion_waits_for_its_owner(cx: &mut TestAppContext) {
    let (log, mut cx) = accordion(cx, AccordionType::Multiple, Some(vec!["b"]));
    assert!(shown(&mut cx, "b"));
    click(&mut cx, header(0));
    assert_eq!(taken(&log), ["b,a"]);
    assert!(!shown(&mut cx, "a"), "the owner did not apply the change");
}

#[test]
fn toggle_value_rules() {
    let open = [SharedString::from("a")];
    assert_eq!(toggle_value(&open, &"b".into(), AccordionType::Single), vec![SharedString::from("b")]);
    assert!(toggle_value(&open, &"a".into(), AccordionType::Single).is_empty());
    assert_eq!(toggle_value(&open, &"b".into(), AccordionType::Multiple).len(), 2);
}

struct CollapsibleHost {
    log: Log,
    open: Option<bool>,
}

impl Render for CollapsibleHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        let collapsible = Collapsible::new("advanced")
            .title("Advanced options")
            .meta("3")
            .child(content("body"))
            .on_open_change(cx.listener(move |this, open: &bool, _, cx| {
                log.borrow_mut().push(format!("{open}"));
                if this.open.is_some() {
                    this.open = Some(*open);
                    cx.notify();
                }
            }));
        let collapsible = match self.open {
            Some(open) => collapsible.open(open),
            None => collapsible,
        };
        div().w(px(300.)).child(collapsible)
    }
}

#[gpui::test]
fn collapsible_toggles_by_click_and_keyboard(cx: &mut TestAppContext) {
    let log = log();
    let host_log = log.clone();
    let mut cx = open(cx, move |_, cx| cx.new(|_| CollapsibleHost { log: host_log, open: None }).into());
    assert!(!shown(&mut cx, "body"));
    click(&mut cx, at(100., 18.));
    assert!(shown(&mut cx, "body"));
    tab(&mut cx);
    press(&mut cx, "enter");
    assert!(!shown(&mut cx, "body"));
    press(&mut cx, "space");
    assert!(shown(&mut cx, "body"));
    assert_eq!(taken(&log), ["true", "false", "true"]);
}

#[gpui::test]
fn controlled_collapsible_follows_its_owner(cx: &mut TestAppContext) {
    let log = log();
    let host_log = log.clone();
    let mut cx = open(cx, move |_, cx| cx.new(|_| CollapsibleHost { log: host_log, open: Some(true) }).into());
    assert!(shown(&mut cx, "body"));
    click(&mut cx, at(100., 18.));
    assert!(!shown(&mut cx, "body"));
    assert_eq!(taken(&log), ["false"]);
}
