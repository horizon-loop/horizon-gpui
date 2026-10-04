//! ModelPicker behaviour: opening from the trigger, keyboard list navigation (web `ModelList`), choosing,
//! controlled and uncontrolled value and open state, disabled.

use gpui::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_chat::{DEFAULT_MODEL_ID, DEFAULT_MODELS, ModelPicker};
use horizon_core::infra::overlay;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Log {
    values: Vec<SharedString>,
    opens: Vec<bool>,
}

/// Hosts one picker at (20, 20); `controlled` passes `value(..)` from the host and stores what the picker reports.
struct Host {
    log: Rc<RefCell<Log>>,
    controlled: Option<SharedString>,
    open: Option<bool>,
    disabled: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (values, opens) = (self.log.clone(), self.log.clone());
        let host = cx.entity().downgrade();
        let mut picker = ModelPicker::new("picker")
            .models(DEFAULT_MODELS)
            .default_value(DEFAULT_MODEL_ID)
            .disabled(self.disabled)
            .on_value_change(move |id, window, cx| {
                values.borrow_mut().values.push(id.clone());
                let (host, id) = (host.clone(), id.clone());
                window.defer(cx, move |_, cx| {
                    let _ = host.update(cx, |host, cx| {
                        if host.controlled.is_some() {
                            host.controlled = Some(id);
                            cx.notify();
                        }
                    });
                });
            })
            .on_open_change(move |open, _, _| opens.borrow_mut().opens.push(open));
        if let Some(value) = &self.controlled {
            picker = picker.value(value.clone());
        }
        if let Some(open) = self.open {
            picker = picker.open(open);
        }
        div().size_full().p(px(20.)).child(picker)
    }
}

fn setup(cx: &mut TestAppContext, host: Host) -> (VisualTestContext, gpui::Entity<Host>) {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let mut entity = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let view = cx.new(|_| host);
            entity = Some(view.clone());
            infra::window_root(view.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, _| window.activate_window());
    draw(&mut cx);
    (cx, entity.unwrap())
}

fn host(log: &Rc<RefCell<Log>>) -> Host {
    Host { log: log.clone(), controlled: None, open: None, disabled: false }
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

/// The trigger: a 30px keycap at (20, 20).
fn click_trigger(cx: &mut VisualTestContext) {
    cx.simulate_click(point(px(40.), px(35.)), Default::default());
    draw(cx);
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

fn open_count(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx: &mut App| overlay::open_ids(window, cx).len())
}

#[gpui::test]
fn click_opens_and_keys_choose(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Log::default()));
    let (mut cx, _) = setup(cx, host(&log));
    click_trigger(&mut cx);
    assert_eq!(open_count(&mut cx), 1);
    assert_eq!(log.borrow().opens, [true]);

    // The highlight starts on the chosen model (Deep); Down moves to Balanced, Enter chooses it and closes.
    keys(&mut cx, "down enter");
    assert_eq!(open_count(&mut cx), 0);
    assert_eq!(log.borrow().values, ["apollo-balanced"]);
    assert_eq!(log.borrow().opens, [true, false]);

    // Uncontrolled: the picker keeps the choice; reopening starts on it, Up twice wraps to Fast.
    click_trigger(&mut cx);
    keys(&mut cx, "up up space");
    assert_eq!(log.borrow().values, ["apollo-balanced", "apollo-fast"]);
}

#[gpui::test]
fn home_end_and_choosing_the_current_model_reports_nothing(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Log::default()));
    let (mut cx, _) = setup(cx, host(&log));
    click_trigger(&mut cx);
    keys(&mut cx, "end home enter");
    assert!(log.borrow().values.is_empty(), "Deep was already chosen");
    assert_eq!(open_count(&mut cx), 0);
}

#[gpui::test]
fn escape_and_trigger_close(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Log::default()));
    let (mut cx, _) = setup(cx, host(&log));
    click_trigger(&mut cx);
    keys(&mut cx, "escape");
    assert_eq!(open_count(&mut cx), 0);
    click_trigger(&mut cx);
    assert_eq!(open_count(&mut cx), 1);
    click_trigger(&mut cx);
    assert_eq!(open_count(&mut cx), 0);
    assert_eq!(log.borrow().opens, [true, false, true, false]);
}

#[gpui::test]
fn controlled_value_follows_the_owner(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Log::default()));
    let mut controlled = host(&log);
    controlled.controlled = Some("apollo-fast".into());
    let (mut cx, view) = setup(cx, controlled);
    click_trigger(&mut cx);
    // Starts on Fast (the controlled value): Up moves to Balanced.
    keys(&mut cx, "up enter");
    assert_eq!(log.borrow().values, ["apollo-balanced"]);
    draw(&mut cx);
    assert_eq!(view.read_with(&cx, |host, _| host.controlled.clone()), Some("apollo-balanced".into()));
}

#[gpui::test]
fn controlled_open_and_disabled(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Log::default()));
    let mut open = host(&log);
    open.open = Some(true);
    let (mut cx, view) = setup(cx, open);
    assert_eq!(open_count(&mut cx), 1, "open(true) opens after the first frame");
    view.update(&mut cx, |host, cx| {
        host.open = Some(false);
        cx.notify();
    });
    draw(&mut cx);
    assert_eq!(open_count(&mut cx), 0);

    view.update(&mut cx, |host, cx| {
        host.open = None;
        host.disabled = true;
        cx.notify();
    });
    draw(&mut cx);
    click_trigger(&mut cx);
    assert_eq!(open_count(&mut cx), 0, "disabled never opens");
}
