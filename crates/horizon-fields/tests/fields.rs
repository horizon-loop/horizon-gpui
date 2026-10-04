//! InlineEdit, NumberField, ShortcutInput, SearchField: typing, stepping, capture, value flow.

mod common;

use common::*;
use gpui::{AppContext, Focusable, Modifiers, ModifiersChangedEvent, SharedString, TestAppContext};
use horizon_fields::{InlineEdit, NumberField, SearchField, ShortcutInput};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

#[gpui::test]
fn inline_edit_commit_and_cancel(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let changes = log.clone();
    let (mut h, edit) = setup(cx, move |window, cx| {
        cx.new(|cx| {
            InlineEdit::new("branch", window, cx)
                .default_value("main")
                .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
        })
    });

    // A click opens the editor with the value as draft and focuses it.
    click(&mut h.cx, 30., 32.);
    assert!(h.cx.update(|_, cx| edit.read(cx).is_editing()));
    let input = h.cx.update(|_, cx| edit.read(cx).focus_handle(cx));
    assert!(is_focused(&mut h.cx, &input));

    keys(&mut h.cx, "cmd-a");
    type_text(&mut h.cx, "dev");
    assert_eq!(h.cx.update(|_, cx| edit.read(cx).draft(cx)), "dev");
    assert_eq!(h.cx.update(|_, cx| edit.read(cx).value()), "main", "the value changes only on commit");

    // Enter commits, closes the editor and puts focus back on the text.
    keys(&mut h.cx, "enter");
    assert!(!h.cx.update(|_, cx| edit.read(cx).is_editing()));
    assert_eq!(h.cx.update(|_, cx| edit.read(cx).value()), "dev");
    assert_eq!(*log.borrow(), ["dev"]);
    let button = h.cx.update(|_, cx| edit.read(cx).focus_handle(cx));
    assert!(is_focused(&mut h.cx, &button), "focus returns to the text");

    // Enter on the focused text opens the editor again (GPUI keyboard activation); Escape cancels.
    press(&mut h.cx, "enter");
    assert!(h.cx.update(|_, cx| edit.read(cx).is_editing()));
    type_text(&mut h.cx, "-x");
    keys(&mut h.cx, "escape");
    assert!(!h.cx.update(|_, cx| edit.read(cx).is_editing()));
    assert_eq!(h.cx.update(|_, cx| edit.read(cx).value()), "dev", "Escape keeps the old value");
    assert_eq!(log.borrow().len(), 1);

    // Blur commits.
    press(&mut h.cx, "enter");
    keys(&mut h.cx, "cmd-a");
    type_text(&mut h.cx, "release");
    focus_elsewhere(&mut h);
    assert!(!h.cx.update(|_, cx| edit.read(cx).is_editing()));
    assert_eq!(h.cx.update(|_, cx| edit.read(cx).value()), "release");
    assert_eq!(*log.borrow(), ["dev", "release"]);

    // An unchanged commit reports nothing.
    press(&mut h.cx, "enter");
    keys(&mut h.cx, "enter");
    assert_eq!(log.borrow().len(), 2);
}

#[gpui::test]
fn inline_edit_disabled_does_not_edit(cx: &mut TestAppContext) {
    let (mut h, edit) =
        setup(cx, |window, cx| cx.new(|cx| InlineEdit::new("b", window, cx).default_value("release/2.4").disabled(true)));
    click(&mut h.cx, 30., 32.);
    assert!(!h.cx.update(|_, cx| edit.read(cx).is_editing()));
}

#[gpui::test]
fn number_field_stepping_and_typing(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let changes = log.clone();
    let (mut h, field) = setup(cx, move |window, cx| {
        cx.new(|cx| {
            NumberField::new("indent", window, cx)
                .default_value(4.)
                .min(0.)
                .max(6.)
                .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
        })
    });
    let input = h.cx.update(|_, cx| field.read(cx).focus_handle(cx));
    focus(&mut h.cx, &input);

    keys(&mut h.cx, "up");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 5.);
    keys(&mut h.cx, "up up up");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 6., "clamped to max");
    assert_eq!(*log.borrow(), ["5", "6"], "no event once the value stops changing");
    keys(&mut h.cx, "down");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 5.);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).input().read(cx).value()), "5", "the editor shows the value");

    // Typing edits a draft; Enter commits it clamped.
    keys(&mut h.cx, "cmd-a");
    type_text(&mut h.cx, "42");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 5., "the draft is not the value yet");
    keys(&mut h.cx, "enter");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 6.);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).text()), "6");

    // An unparsable draft reverts on blur; Up from a typed draft steps from it.
    keys(&mut h.cx, "cmd-a");
    type_text(&mut h.cx, "abc");
    focus_elsewhere(&mut h);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 6.);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).text()), "6");
    focus(&mut h.cx, &input);
    keys(&mut h.cx, "cmd-a");
    type_text(&mut h.cx, "2");
    keys(&mut h.cx, "up");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 3.);

    // The steppers step and keep focus in the editor.
    let up = h.cx.debug_bounds("hz-number-up").expect("stepper painted").center();
    click_at(&mut h.cx, up);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 4.);
    let down = h.cx.debug_bounds("hz-number-down").expect("stepper painted").center();
    click_at(&mut h.cx, down);
    click_at(&mut h.cx, down);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).value()), 2.);
    assert!(is_focused(&mut h.cx, &input));

    // Controlled update: no event.
    let before = log.borrow().len();
    h.cx.update(|window, cx| field.update(cx, |field, cx| field.set_value(1., window, cx)));
    assert_eq!(log.borrow().len(), before);
    assert_eq!(h.cx.update(|_, cx| field.read(cx).text()), "1");
}

#[gpui::test]
fn number_field_fractional_steps(cx: &mut TestAppContext) {
    let (mut h, field) =
        setup(cx, |window, cx| cx.new(|cx| NumberField::new("ratio", window, cx).default_value(0.1).step(0.1).max(1.)));
    let input = h.cx.update(|_, cx| field.read(cx).focus_handle(cx));
    focus(&mut h.cx, &input);
    keys(&mut h.cx, "up up");
    assert_eq!(h.cx.update(|_, cx| field.read(cx).text()), "0.3", "rounded to the step's precision (no 0.30000000000000004)");
}

#[gpui::test]
fn shortcut_input_capture(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let changes = log.clone();
    let (mut h, input) = setup(cx, move |window, cx| {
        cx.new(|cx| {
            ShortcutInput::new("find", window, cx)
                .default_value(["⌘", "J"])
                .on_change(move |keys, _, _| changes.borrow_mut().push(keys.join("")))
        })
    });
    let at = h.cx.debug_bounds("hz-shortcut-input").expect("painted").center();
    click_at(&mut h.cx, at);
    let handle = h.cx.update(|_, cx| input.read(cx).focus_handle(cx));
    assert!(is_focused(&mut h.cx, &handle), "a click focuses it to record");

    // Held modifiers show live, then the key completes the shortcut (the physical key, uppercased).
    h.cx.update(|window, cx| {
        let modifiers = Modifiers { platform: true, shift: true, ..Modifiers::default() };
        window.dispatch_event(gpui::PlatformInput::ModifiersChanged(ModifiersChangedEvent { modifiers, capslock: Default::default() }), cx);
    });
    draw(&mut h.cx);
    let shown: Vec<SharedString> = h.cx.update(|_, cx| input.read(cx).shown().to_vec());
    assert_eq!(shown, ["⌘", "⇧"]);
    keys(&mut h.cx, "cmd-shift-p");
    assert_eq!(*log.borrow(), ["⌘⇧P"]);
    let value: Vec<SharedString> = h.cx.update(|_, cx| input.read(cx).value().to_vec());
    assert_eq!(value, ["⌘", "⇧", "P"]);

    keys(&mut h.cx, "ctrl-r");
    assert_eq!(log.borrow().last().map(String::as_str), Some("⌃R"));
    keys(&mut h.cx, "f5");
    assert_eq!(log.borrow().last().map(String::as_str), Some("F5"));

    // Backspace clears; Escape ends recording (blurs).
    keys(&mut h.cx, "backspace");
    assert!(h.cx.update(|_, cx| input.read(cx).value().is_empty()));
    assert_eq!(log.borrow().last().map(String::as_str), Some(""));
    keys(&mut h.cx, "escape");
    assert!(!is_focused(&mut h.cx, &handle));
    assert_eq!(log.borrow().len(), 4, "Escape is not recorded");
}

#[gpui::test]
fn shortcut_input_disabled_ignores_keys(cx: &mut TestAppContext) {
    let (mut h, input) =
        setup(cx, |window, cx| cx.new(|cx| ShortcutInput::new("q", window, cx).default_value(["⌘", "Q"]).disabled(true)));
    let at = h.cx.debug_bounds("hz-shortcut-input").expect("painted").center();
    click_at(&mut h.cx, at);
    let handle = h.cx.update(|_, cx| input.read(cx).focus_handle(cx));
    assert!(!is_focused(&mut h.cx, &handle), "disabled is not focusable");
}

#[gpui::test]
fn search_field_types_clears_and_loads(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let changes = log.clone();
    let (mut h, search) = setup(cx, move |_, cx| {
        cx.new(|cx| {
            SearchField::new("search", cx)
                .shortcut(["⌘", "K"])
                .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
        })
    });
    let field = h.cx.update(|_, cx| search.read(cx).field().cloned()).expect("built on first render");
    let handle = h.cx.update(|_, cx| field.read(cx).focus_handle(cx));
    focus(&mut h.cx, &handle);
    type_text(&mut h.cx, "rate");
    assert_eq!(h.cx.update(|_, cx| search.read(cx).value(cx)), "rate");
    assert_eq!(log.borrow().last().map(String::as_str), Some("rate"));

    // The clear button (clearable by default) empties it.
    let clear = h.cx.debug_bounds("hz-field-clear").expect("clear button while non-empty").center();
    click_at(&mut h.cx, clear);
    assert_eq!(h.cx.update(|_, cx| search.read(cx).value(cx)), "");
    assert_eq!(log.borrow().last().map(String::as_str), Some(""));

    h.cx.update(|_, cx| search.update(cx, |search, cx| search.set_loading(true, cx)));
    draw(&mut h.cx);
    assert!(h.cx.update(|_, cx| search.read(cx).is_loading()));
}
