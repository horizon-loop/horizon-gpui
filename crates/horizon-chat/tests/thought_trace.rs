//! ThoughtTrace behaviour: the header toggles the collapse (uncontrolled keeps its own state, controlled reports and
//! waits for the owner), keyboard activation, and the simulation (steps every 900 ms, then `on_settled` once; instant
//! under reduced motion).

use gpui::{
    AppContext, Bounds, Context, InputEvent, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ParentElement,
    Render, Styled, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_chat::prelude::*;
use horizon_core::{Theme, ThemeName, ThemeOptions, infra};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy)]
enum Mode {
    Uncontrolled { default_collapsed: bool },
    Controlled,
}

struct Host {
    mode: Mode,
    collapsed: bool,
    simulate: bool,
    changes: Rc<RefCell<Vec<bool>>>,
    settled: Rc<Cell<usize>>,
}

fn steps() -> Vec<ThoughtStep> {
    vec![
        ThoughtStep::new("read", "Reading InvoiceService.kt", ThoughtStatus::Done),
        ThoughtStep::new("find", "Finding RateTable usages", ThoughtStatus::Done),
        ThoughtStep::new("plan", "Planning the edit", ThoughtStatus::Active),
        ThoughtStep::new("tests", "Choosing tests to run", ThoughtStatus::Pending),
    ]
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let changes = self.changes.clone();
        let settled = self.settled.clone();
        let this = cx.entity().downgrade();
        let mut trace = ThoughtTrace::new("trace", ThoughtTraceData::steps(steps()))
            .simulate(self.simulate)
            .on_settled(move |_, _| settled.set(settled.get() + 1))
            .on_collapsed_change(move |next, _, cx| {
                changes.borrow_mut().push(*next);
                // A controlled owner stores the value; an uncontrolled one just listens.
                this.update(cx, |host, cx| {
                    if matches!(host.mode, Mode::Controlled) {
                        host.collapsed = *next;
                        cx.notify();
                    }
                })
                .ok();
            });
        trace = match self.mode {
            Mode::Uncontrolled { default_collapsed } => trace.default_collapsed(default_collapsed),
            Mode::Controlled => trace.collapsed(self.collapsed),
        };
        div().size_full().child(trace)
    }
}

struct Harness {
    changes: Rc<RefCell<Vec<bool>>>,
    settled: Rc<Cell<usize>>,
    cx: VisualTestContext,
}

fn setup(cx: &mut TestAppContext, mode: Mode, simulate: bool, reduced: bool) -> Harness {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    if reduced {
        cx.update(|cx| cx.global_mut::<Theme>().reduced_motion = true);
    }
    let changes = Rc::new(RefCell::new(Vec::new()));
    let settled = Rc::new(Cell::new(0));
    let (c, s) = (changes.clone(), settled.clone());
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(600.), px(400.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let host = cx.new(|_| Host { mode, collapsed: false, simulate, changes: c, settled: s });
            infra::window_root(host.into(), window, cx)
        })
        .unwrap()
    });
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    Harness { changes, settled, cx }
}

/// The header sits at the window origin: 28px tall.
fn click_header(cx: &mut VisualTestContext) {
    cx.simulate_click(point(px(30.), px(14.)), Modifiers::none());
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn uncontrolled_header_toggles_its_own_state(cx: &mut TestAppContext) {
    let mut h = setup(cx, Mode::Uncontrolled { default_collapsed: false }, false, false);
    click_header(&mut h.cx);
    click_header(&mut h.cx);
    click_header(&mut h.cx);
    assert_eq!(*h.changes.borrow(), vec![true, false, true], "open → collapsed → open → collapsed");
}

#[gpui::test]
fn default_collapsed_starts_collapsed(cx: &mut TestAppContext) {
    let mut h = setup(cx, Mode::Uncontrolled { default_collapsed: true }, false, false);
    click_header(&mut h.cx);
    assert_eq!(*h.changes.borrow(), vec![false], "the first press opens it");
}

#[gpui::test]
fn controlled_header_follows_the_owner(cx: &mut TestAppContext) {
    let mut h = setup(cx, Mode::Controlled, false, false);
    click_header(&mut h.cx);
    click_header(&mut h.cx);
    assert_eq!(*h.changes.borrow(), vec![true, false]);
}

#[gpui::test]
fn enter_and_space_toggle_the_focused_header(cx: &mut TestAppContext) {
    let mut h = setup(cx, Mode::Uncontrolled { default_collapsed: false }, false, false);
    h.cx.update(|window, cx| window.focus_next(cx));
    h.cx.run_until_parked();
    press(&mut h.cx, "enter");
    press(&mut h.cx, "space");
    assert_eq!(*h.changes.borrow(), vec![true, false]);
}

#[gpui::test]
fn simulation_advances_a_step_every_900ms_then_settles_once(cx: &mut TestAppContext) {
    let mut h = setup(cx, Mode::Uncontrolled { default_collapsed: false }, true, false);
    // Four steps: settled after 4 × 900 ms.
    h.cx.executor().advance_clock(Duration::from_millis(3500));
    h.cx.run_until_parked();
    assert_eq!(h.settled.get(), 0, "still thinking after 3.5 s");
    h.cx.executor().advance_clock(Duration::from_millis(200));
    h.cx.run_until_parked();
    assert_eq!(h.settled.get(), 1, "settled after the fourth step");
    // More frames of the same content do not fire again.
    click_header(&mut h.cx);
    h.cx.executor().advance_clock(Duration::from_secs(5));
    h.cx.run_until_parked();
    assert_eq!(h.settled.get(), 1);
}

#[gpui::test]
fn reduced_motion_settles_the_simulation_at_once(cx: &mut TestAppContext) {
    let h = setup(cx, Mode::Uncontrolled { default_collapsed: false }, true, true);
    assert_eq!(h.settled.get(), 1, "no timer: settled on the first frame");
}

#[gpui::test]
fn without_simulate_nothing_settles(cx: &mut TestAppContext) {
    let h = setup(cx, Mode::Uncontrolled { default_collapsed: false }, false, false);
    h.cx.executor().advance_clock(Duration::from_secs(10));
    h.cx.run_until_parked();
    assert_eq!(h.settled.get(), 0, "on_settled belongs to simulated traces");
}
