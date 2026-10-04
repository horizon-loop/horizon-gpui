//! PromptComposer behaviour: typing and change reports, Enter sends / Shift+Enter breaks the line, busy, the slash
//! and @-mention menus with keyboard navigation, dismissal, controlled value, chip removal and disabled.

use gpui::{
    AnyView, App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_chat::{Attachment, DEFAULT_MODELS, DEMO_COMMANDS, DEMO_MENTIONS, PromptComposer, PromptSubmit};
use horizon_core::components::FileKind;
use horizon_core::infra::overlay;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Log {
    changes: Vec<SharedString>,
    submits: Vec<PromptSubmit>,
    stops: usize,
    attachments: Vec<Vec<SharedString>>,
}

struct Page {
    composer: AnyView,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().pt(px(300.)).px(px(20.)).child(div().w(px(600.)).child(self.composer.clone()))
    }
}

/// A 800×600 window holding one composer (600px wide, 300px down so the menu fits above it).
fn setup(
    cx: &mut TestAppContext,
    build: impl FnOnce(PromptComposer) -> PromptComposer,
) -> (VisualTestContext, Entity<PromptComposer>, Rc<RefCell<Log>>) {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let log = Rc::new(RefCell::new(Log::default()));
    let mut composer = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let (changes, submits, stops, attachments) = (log.clone(), log.clone(), log.clone(), log.clone());
            let entity = cx.new(|cx| {
                build(
                    PromptComposer::new("composer", window, cx)
                        .commands(DEMO_COMMANDS)
                        .mentions(DEMO_MENTIONS)
                        .models(DEFAULT_MODELS)
                        .on_change(move |value, _, _| changes.borrow_mut().changes.push(value.clone()))
                        .on_submit(move |submit, _, _| submits.borrow_mut().submits.push(submit.clone()))
                        .on_stop(move |_, _| stops.borrow_mut().stops += 1)
                        .on_attachments_change(move |list, _, _| {
                            attachments.borrow_mut().attachments.push(list.iter().map(|a| a.id.clone()).collect())
                        }),
                )
            });
            composer = Some(entity.clone());
            let page = cx.new(|_| Page { composer: entity.into() });
            infra::window_root(page.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, _| window.activate_window());
    draw(&mut cx);
    let composer = composer.unwrap();
    composer.update_in(&mut cx, |composer, window, cx| composer.focus(window, cx));
    draw(&mut cx);
    (cx, composer, log)
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    draw(cx);
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

fn value(cx: &mut VisualTestContext, composer: &Entity<PromptComposer>) -> SharedString {
    composer.read_with(cx, |composer, _| composer.value())
}

fn menu(cx: &mut VisualTestContext, composer: &Entity<PromptComposer>) -> Option<SharedString> {
    composer.read_with(cx, |composer, cx| composer.highlighted(cx))
}

/// A full key press (down + up): GPUI clicks focused elements on Space/Enter key-up.
fn press(cx: &mut VisualTestContext, key: &str) {
    use gpui::InputEvent;
    let keystroke = gpui::Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(
            gpui::KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(),
            cx,
        );
        window.dispatch_event(gpui::KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    draw(cx);
}

fn open_layers(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx: &mut App| overlay::open_ids(window, cx).len())
}

#[gpui::test]
fn enter_sends_and_clears(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c.attachments([Attachment::new("a1", "RateTable.kt").kind(FileKind::Kotlin)]));
    type_text(&mut cx, "  Fix the rate lookup ");
    assert_eq!(value(&mut cx, &composer), "  Fix the rate lookup ");
    assert_eq!(log.borrow().changes.last().map(|s| s.as_ref()), Some("  Fix the rate lookup "));

    keys(&mut cx, "enter");
    let submit = log.borrow().submits.last().cloned().expect("Enter sends");
    assert_eq!(submit.text, "Fix the rate lookup");
    assert_eq!(submit.attachments.iter().map(|a| a.id.as_ref()).collect::<Vec<_>>(), ["a1"]);
    assert_eq!(submit.model.as_deref(), Some("apollo-deep"));
    assert_eq!(value(&mut cx, &composer), "");
    assert!(composer.read_with(&cx, |c, _| c.attachments_list().is_empty()));
    assert_eq!(log.borrow().attachments.last(), Some(&Vec::new()));

    // Nothing to send: Enter does nothing.
    keys(&mut cx, "enter");
    assert_eq!(log.borrow().submits.len(), 1);
}

#[gpui::test]
fn shift_enter_breaks_the_line(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c);
    type_text(&mut cx, "one");
    keys(&mut cx, "shift-enter");
    type_text(&mut cx, "two");
    assert_eq!(value(&mut cx, &composer), "one\ntwo");
    assert!(log.borrow().submits.is_empty());
}

#[gpui::test]
fn busy_holds_enter(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c.busy(true).default_value("Run the billing tests"));
    keys(&mut cx, "enter");
    assert!(log.borrow().submits.is_empty(), "busy: Enter does not send");
    assert_eq!(value(&mut cx, &composer), "Run the billing tests");
    composer.update(&mut cx, |c, cx| c.set_busy(false, cx));
    draw(&mut cx);
    keys(&mut cx, "enter");
    assert_eq!(log.borrow().submits.len(), 1);
}

#[gpui::test]
fn slash_menu_filters_and_enter_chooses(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c);
    type_text(&mut cx, "/");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("explain"));
    assert_eq!(open_layers(&mut cx), 1);
    type_text(&mut cx, "te");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("test"), "prefix filter: only /test");

    keys(&mut cx, "enter");
    assert_eq!(value(&mut cx, &composer), "/test ");
    assert!(log.borrow().submits.is_empty(), "Enter chose, it did not send");
    assert_eq!(open_layers(&mut cx), 0);
    assert_eq!(menu(&mut cx, &composer), None);
}

#[gpui::test]
fn slash_menu_keys_wrap(cx: &mut TestAppContext) {
    let (mut cx, composer, _) = setup(cx, |c| c);
    type_text(&mut cx, "/");
    keys(&mut cx, "down down");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("test"));
    keys(&mut cx, "up up up");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("doc"), "Up from the first wraps to the last");
    keys(&mut cx, "tab");
    assert_eq!(value(&mut cx, &composer), "/doc ");
}

#[gpui::test]
fn mention_adds_a_chip(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c);
    type_text(&mut cx, "Use @rate");
    // Labels containing "rate": RateTable.kt, MissingRateException.kt, RateTable.lookup.
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("m-rate"));
    keys(&mut cx, "down");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("m-missing"));
    keys(&mut cx, "enter");
    assert_eq!(value(&mut cx, &composer), "Use @MissingRateException.kt ");
    assert_eq!(log.borrow().attachments.last().cloned(), Some(vec!["m-missing".into()]));
    let kind = composer.read_with(&cx, |c, _| c.attachments_list()[0].kind);
    assert_eq!(kind, Some(FileKind::Kotlin));
}

#[gpui::test]
fn escape_dismisses_until_the_text_changes(cx: &mut TestAppContext) {
    let (mut cx, composer, _) = setup(cx, |c| c);
    type_text(&mut cx, "@");
    assert!(menu(&mut cx, &composer).is_some());
    keys(&mut cx, "escape");
    assert_eq!(menu(&mut cx, &composer), None);
    assert_eq!(open_layers(&mut cx), 0);
    assert_eq!(value(&mut cx, &composer), "@", "Escape keeps the text");
    type_text(&mut cx, "R");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("m-invoice"), "typing reopens it");
}

#[gpui::test]
fn caret_moves_close_and_reopen_the_menu(cx: &mut TestAppContext) {
    let (mut cx, composer, _) = setup(cx, |c| c);
    type_text(&mut cx, "/fix it");
    assert_eq!(menu(&mut cx, &composer), None);
    // Back to just after "/fix": the caret completes "/fix" again.
    keys(&mut cx, "left left left");
    assert_eq!(menu(&mut cx, &composer).as_deref(), Some("fix"));
    keys(&mut cx, "right");
    assert_eq!(menu(&mut cx, &composer), None);
}

#[gpui::test]
fn set_value_is_not_echoed(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c);
    composer.update_in(&mut cx, |c, window, cx| c.set_value("Explain RateTable", window, cx));
    draw(&mut cx);
    assert_eq!(value(&mut cx, &composer), "Explain RateTable");
    assert!(log.borrow().changes.is_empty());
    // The caret sits at the end: typing appends.
    type_text(&mut cx, ".");
    assert_eq!(value(&mut cx, &composer), "Explain RateTable.");
}

#[gpui::test]
fn chip_remove_hands_focus_on(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| {
        c.attachments([Attachment::new("a1", "InvoiceService.kt"), Attachment::new("a2", "RateTable.kt")])
    });
    // Shift+Tab from the text reaches the last chip's remove button; Space removes that chip.
    keys(&mut cx, "shift-tab");
    press(&mut cx, "space");
    assert_eq!(log.borrow().attachments.last().cloned(), Some(vec![SharedString::from("a1")]));
    // Focus moved to the remaining chip's remove button: Space again removes it, then focus returns to the text.
    press(&mut cx, "space");
    assert_eq!(log.borrow().attachments.last().cloned(), Some(Vec::new()));
    type_text(&mut cx, "x");
    assert_eq!(value(&mut cx, &composer), "x");
}

#[gpui::test]
fn disabled_takes_no_input_and_opens_no_menu(cx: &mut TestAppContext) {
    let (mut cx, composer, log) = setup(cx, |c| c.disabled(true).default_value("/te"));
    assert_eq!(menu(&mut cx, &composer), None);
    assert_eq!(open_layers(&mut cx), 0);
    type_text(&mut cx, "x");
    keys(&mut cx, "enter");
    assert_eq!(value(&mut cx, &composer), "/te");
    assert!(log.borrow().submits.is_empty());
}
