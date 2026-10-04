//! Select and Combobox: opening, keyboard selection, pointer selection, dismissal, value flow.

mod common;

use common::*;
use gpui::{AppContext, Focusable, SharedString, TestAppContext};
use horizon_core::components::IconName;
use horizon_fields::{Combobox, Select, SelectOption};
use std::cell::RefCell;
use std::rc::Rc;

fn runtimes() -> Vec<SelectOption> {
    vec![
        SelectOption::new("runtime-21", "Runtime 21").description("LTS").icon(IconName::Cpu),
        SelectOption::new("runtime-17", "Runtime 17").description("LTS").icon(IconName::Cpu),
        SelectOption::new("native-image", "Native image").group("Native"),
        SelectOption::new("native-preview", "Native preview").group("Native").disabled(true),
        SelectOption::new("graal", "Graal"),
    ]
}

type Log = Rc<RefCell<Vec<String>>>;

fn select(cx: &mut TestAppContext, log: &Log) -> (Harness, gpui::Entity<Select>) {
    let log = log.clone();
    setup(cx, move |_, cx| {
        cx.new(|cx| {
            Select::new("runtime", cx).options(runtimes()).default_value("runtime-17").on_change(move |value, _, _| {
                log.borrow_mut().push(value.to_string());
            })
        })
    })
}

fn highlighted(h: &mut Harness, select: &gpui::Entity<Select>) -> Option<SharedString> {
    h.cx.update(|_, cx| select.read(cx).highlighted(cx))
}

#[gpui::test]
fn select_keyboard_selection(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (mut h, select) = select(cx, &log);
    let trigger = h.cx.update(|_, cx| select.read(cx).focus_handle(cx));
    focus(&mut h.cx, &trigger);

    // Down opens the list; the chosen option starts highlighted and the list owns focus.
    keys(&mut h.cx, "down");
    assert!(h.cx.update(|_, cx| select.read(cx).is_open()));
    assert_eq!(open_overlays(&mut h.cx), 1);
    assert!(!is_focused(&mut h.cx, &trigger), "focus moved into the list");
    assert_eq!(highlighted(&mut h, &select).as_deref(), Some("runtime-17"));

    // Display order: ungrouped first (21, 17, Graal), then the Native group; the disabled row is skipped.
    keys(&mut h.cx, "down");
    assert_eq!(highlighted(&mut h, &select).as_deref(), Some("graal"), "ungrouped options come first");
    keys(&mut h.cx, "down down");
    assert_eq!(highlighted(&mut h, &select).as_deref(), Some("runtime-21"), "disabled skipped, wraps around");
    keys(&mut h.cx, "end");
    assert_eq!(highlighted(&mut h, &select).as_deref(), Some("native-image"), "End = last enabled");
    keys(&mut h.cx, "home");
    assert_eq!(highlighted(&mut h, &select).as_deref(), Some("runtime-21"));
    keys(&mut h.cx, "g");
    assert_eq!(highlighted(&mut h, &select).as_deref(), Some("graal"), "typeahead");

    keys(&mut h.cx, "enter");
    assert_eq!(h.cx.update(|_, cx| select.read(cx).value()).as_deref(), Some("graal"));
    assert_eq!(*log.borrow(), ["graal"]);
    assert!(!h.cx.update(|_, cx| select.read(cx).is_open()));
    assert_eq!(open_overlays(&mut h.cx), 0);
    assert!(is_focused(&mut h.cx, &trigger), "focus returns to the trigger");

    // Escape closes without choosing; Space opens too (Enter/Space activate the trigger).
    press(&mut h.cx, "space");
    assert!(h.cx.update(|_, cx| select.read(cx).is_open()));
    keys(&mut h.cx, "down escape");
    assert!(!h.cx.update(|_, cx| select.read(cx).is_open()));
    assert_eq!(*log.borrow(), ["graal"], "Escape chooses nothing");
    assert!(is_focused(&mut h.cx, &trigger));

    // Tab closes the list.
    press(&mut h.cx, "enter");
    assert!(h.cx.update(|_, cx| select.read(cx).is_open()));
    keys(&mut h.cx, "tab");
    assert!(!h.cx.update(|_, cx| select.read(cx).is_open()));
}

#[gpui::test]
fn select_pointer_selection(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (mut h, select) = select(cx, &log);
    let trigger = h.cx.debug_bounds("hz-select-trigger").expect("trigger painted").center();
    click_at(&mut h.cx, trigger);
    assert!(h.cx.update(|_, cx| select.read(cx).is_open()));

    // A second press on the trigger toggles it closed (it is not an "outside" press).
    click_at(&mut h.cx, trigger);
    assert!(!h.cx.update(|_, cx| select.read(cx).is_open()));

    // Rows: tray 6px below the 34px well at y=20, 8px padding, 36px rows. The first row is Runtime 21.
    click_at(&mut h.cx, trigger);
    click(&mut h.cx, 100., 20. + 34. + 6. + 8. + 18.);
    assert_eq!(h.cx.update(|_, cx| select.read(cx).value()).as_deref(), Some("runtime-21"));
    assert_eq!(*log.borrow(), ["runtime-21"]);
    assert_eq!(open_overlays(&mut h.cx), 0);

    // An outside press closes it without choosing.
    click_at(&mut h.cx, trigger);
    click(&mut h.cx, 700., 500.);
    assert!(!h.cx.update(|_, cx| select.read(cx).is_open()));
    assert_eq!(*log.borrow(), ["runtime-21"]);

    // Controlled update: no change event.
    h.cx.update(|_, cx| select.update(cx, |select, cx| select.set_value(Some("graal".into()), cx)));
    assert_eq!(h.cx.update(|_, cx| select.read(cx).value()).as_deref(), Some("graal"));
    assert_eq!(*log.borrow(), ["runtime-21"]);
}

#[gpui::test]
fn select_disabled_does_not_open(cx: &mut TestAppContext) {
    let (mut h, select) = setup(cx, |_, cx| cx.new(|cx| Select::new("s", cx).options(runtimes()).disabled(true)));
    click(&mut h.cx, 100., 37.);
    assert!(!h.cx.update(|_, cx| select.read(cx).is_open()));
    assert_eq!(open_overlays(&mut h.cx), 0);
}

fn branches() -> Vec<SelectOption> {
    ["main", "develop", "feature/rate-table", "feature/apollo-panel", "fix/null-checkout", "release/2.4"]
        .into_iter()
        .map(SelectOption::plain)
        .collect()
}

fn combobox(cx: &mut TestAppContext, log: &Log) -> (Harness, gpui::Entity<Combobox>) {
    let log = log.clone();
    setup(cx, move |window, cx| {
        cx.new(|cx| {
            Combobox::new("branch", window, cx).options(branches()).default_value("main").on_change(move |value, _, _| {
                log.borrow_mut().push(value.to_string());
            })
        })
    })
}

/// What the combobox shows, checked against its editor's text.
fn input_text(h: &mut Harness, combobox: &gpui::Entity<Combobox>) -> SharedString {
    let (text, editor) = h.cx.update(|_, cx| {
        let combobox = combobox.read(cx);
        (combobox.text(), combobox.input().read(cx).value())
    });
    assert_eq!(text, editor, "the editor shows the combobox text");
    text
}

#[gpui::test]
fn combobox_filter_and_keyboard_selection(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (mut h, combobox) = combobox(cx, &log);
    assert_eq!(input_text(&mut h, &combobox), "main", "shows the chosen label");
    let input = h.cx.update(|_, cx| combobox.read(cx).focus_handle(cx));
    focus(&mut h.cx, &input);

    // Typing filters and opens the list; focus stays in the input.
    keys(&mut h.cx, "cmd-a");
    type_text(&mut h.cx, "feat");
    assert!(h.cx.update(|_, cx| combobox.read(cx).is_open()));
    assert!(is_focused(&mut h.cx, &input), "focus stays in the input");
    let shown: Vec<SharedString> = h.cx.update(|_, cx| combobox.read(cx).shown().into_iter().map(|o| o.value).collect());
    assert_eq!(shown, ["feature/rate-table", "feature/apollo-panel"]);

    keys(&mut h.cx, "down");
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).highlighted(cx)).as_deref(), Some("feature/rate-table"));
    keys(&mut h.cx, "down");
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).highlighted(cx)).as_deref(), Some("feature/apollo-panel"));
    keys(&mut h.cx, "down");
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).highlighted(cx)).as_deref(), Some("feature/rate-table"), "wraps");
    keys(&mut h.cx, "up");
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).highlighted(cx)).as_deref(), Some("feature/apollo-panel"));

    keys(&mut h.cx, "enter");
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).value()).as_deref(), Some("feature/apollo-panel"));
    assert_eq!(*log.borrow(), ["feature/apollo-panel"]);
    assert!(!h.cx.update(|_, cx| combobox.read(cx).is_open()));
    assert_eq!(input_text(&mut h, &combobox), "feature/apollo-panel");

    // Down on a closed list opens it.
    keys(&mut h.cx, "down");
    assert!(h.cx.update(|_, cx| combobox.read(cx).is_open()));
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).shown().len()), 6, "no filter without typing");

    // Escape closes and drops typed text.
    type_text(&mut h.cx, "zzz");
    assert!(h.cx.update(|_, cx| combobox.read(cx).shown().is_empty()));
    keys(&mut h.cx, "escape");
    assert!(!h.cx.update(|_, cx| combobox.read(cx).is_open()));
    assert_eq!(input_text(&mut h, &combobox), "feature/apollo-panel", "Escape restores the chosen label");
    assert_eq!(log.borrow().len(), 1);
}

#[gpui::test]
fn combobox_blur_and_pointer(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (mut h, combobox) = combobox(cx, &log);
    let toggle = h.cx.debug_bounds("hz-combobox-toggle").expect("toggle painted").center();
    click_at(&mut h.cx, toggle);
    assert!(h.cx.update(|_, cx| combobox.read(cx).is_open()), "the chevron opens the list");
    let input = h.cx.update(|_, cx| combobox.read(cx).focus_handle(cx));
    assert!(is_focused(&mut h.cx, &input), "the chevron focuses the input");

    // Second row (develop): tray below the 34px well, 8px padding, 36px rows.
    click(&mut h.cx, 100., 20. + 34. + 6. + 8. + 36. + 18.);
    assert_eq!(h.cx.update(|_, cx| combobox.read(cx).value()).as_deref(), Some("develop"));
    assert_eq!(*log.borrow(), ["develop"]);
    assert!(!h.cx.update(|_, cx| combobox.read(cx).is_open()));
    assert!(is_focused(&mut h.cx, &input), "choosing keeps focus in the input");

    // Typing then leaving resets the text to the chosen label and closes the list.
    type_text(&mut h.cx, "x");
    assert!(h.cx.update(|_, cx| combobox.read(cx).is_open()));
    focus_elsewhere(&mut h);
    assert!(!h.cx.update(|_, cx| combobox.read(cx).is_open()));
    assert_eq!(input_text(&mut h, &combobox), "develop");
}
