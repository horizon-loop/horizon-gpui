//! Behaviour of the overlay host, menus, the modal layer and the text field, through a real window root on GPUI's
//! test platform: keys and clicks in, observable state out.

use gpui::{
    AnyView, App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement,
    Point, Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div,
    point, px, size,
};
use horizon_core::infra::anchor::Anchor;
use horizon_core::infra::field::TextField;
use horizon_core::infra::menu::{MenuItem, MenuOptions, MenuPanel, open_menu};
use horizon_core::infra::overlay::{self, CloseReason, ModalPlacement, Overlay, OverlayId, ToasterCorner};
use horizon_core::infra::tooltip::Tooltip;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::time::Duration;
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;

/// The page: a trigger box at (20, 20) 40×40 with an anchor, and a text field below it.
struct Page {
    anchor: Anchor,
    field: Entity<TextField>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(self.anchor.track(div().debug_selector(|| "trigger".into()).size(px(40.))))
            .child(div().w(px(300.)).child(self.field.clone()))
            .child(
                Tooltip::new("tip", "Run tests")
                    .shortcut(["⌘", "R"])
                    .child(div().debug_selector(|| "tip-trigger".into()).size(px(40.))),
            )
    }
}

/// A plain overlay panel: `size` px, its own focus handle, and an optional anchor inside it.
struct Panel {
    name: &'static str,
    size: f32,
    focus: FocusHandle,
    inner: Anchor,
    children: Vec<AnyView>,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.name;
        div()
            .debug_selector(move || name.into())
            .track_focus(&self.focus)
            .size(px(self.size))
            .flex()
            .flex_col()
            .child(self.inner.track(div().debug_selector(move || format!("{name}-inner")).size(px(20.))))
            .children(self.children.iter().cloned())
    }
}

struct Harness {
    page: Entity<Page>,
    cx: VisualTestContext,
}

fn setup(cx: &mut TestAppContext) -> Harness {
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let mut page = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let field = cx.new(|cx| TextField::new("page-field", window, cx).placeholder("Name"));
            let entity = cx.new(|_| Page { anchor: Anchor::new(), field });
            page = Some(entity.clone());
            infra::window_root(entity.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    Harness { page: page.unwrap(), cx }
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn open_ids(cx: &mut VisualTestContext) -> Vec<OverlayId> {
    cx.update(|window, cx| overlay::open_ids(window, cx))
}

fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted")).center()
}

fn click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_click(at, Default::default());
    draw(cx);
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

fn panel(cx: &mut VisualTestContext, name: &'static str, size: f32) -> Entity<Panel> {
    cx.update(|_, cx| cx.new(|cx| Panel { name, size, focus: cx.focus_handle(), inner: Anchor::new(), children: Vec::new() }))
}

fn recorder(log: &Log, name: &'static str) -> impl Fn(CloseReason, &mut Window, &mut App) + 'static {
    let log = log.clone();
    move |reason, _, _| log.borrow_mut().push(format!("{name}:{reason:?}"))
}

fn menu_items(log: &Log) -> Vec<MenuItem> {
    let select = |id: &'static str| {
        let log = log.clone();
        move |_: &mut Window, _: &mut App| log.borrow_mut().push(format!("select:{id}"))
    };
    let checked = log.clone();
    vec![
        MenuItem::action("copy", "Copy path").shortcut("⌘⇧C").on_select(select("copy")),
        MenuItem::action("link", "Copy link").disabled(true).on_select(select("link")),
        MenuItem::action("open", "Open in new window").on_select(select("open")),
        MenuItem::submenu(
            "edit",
            "Edit",
            vec![
                MenuItem::action("rename", "Rename").on_select(select("rename")),
                MenuItem::action("duplicate", "Duplicate").on_select(select("duplicate")),
            ],
        ),
        MenuItem::separator("sep"),
        MenuItem::checkbox("wrap", "Wrap lines", true)
            .on_checked_change(move |value, _, _| checked.borrow_mut().push(format!("wrap:{value}"))),
        MenuItem::action("delete", "Delete").danger(true).on_select(select("delete")),
    ]
}

fn highlighted(cx: &mut VisualTestContext, panel: &Entity<MenuPanel>) -> Option<String> {
    cx.update(|_, cx| panel.read(cx).highlighted().map(|(id, _)| id.to_string()))
}

fn open_test_menu(h: &mut Harness, log: &Log) -> Entity<MenuPanel> {
    let anchor = h.page.read_with(&h.cx, |page, _| page.anchor.clone());
    let items = menu_items(log);
    let options = MenuOptions { keep_open_on: Some(anchor.clone()), on_close: Some(Rc::new(recorder(log, "menu"))), ..MenuOptions::default() };
    let (_, panel) = h.cx.update(|window, cx| open_menu(anchor, items, options, window, cx)).expect("menu opens");
    draw(&mut h.cx);
    panel
}

#[gpui::test]
fn menu_keyboard_navigation(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    // Focus the page field first: closing the menu gives focus back to it.
    let field_focus = h.page.read_with(&h.cx, |page, cx| page.field.read(cx).focus_handle(cx));
    h.cx.update(|window, cx| field_focus.focus(window, cx));
    let menu = open_test_menu(&mut h, &log);
    let cx = &mut h.cx;
    assert_eq!(highlighted(cx, &menu), None);

    keys(cx, "down");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("copy"));
    keys(cx, "down");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("open"), "the disabled row is skipped");
    keys(cx, "end");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("delete"));
    keys(cx, "down");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("copy"), "Down wraps around");
    keys(cx, "home up");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("delete"), "Up wraps around");
    // Typeahead: a letter jumps to the next row starting with it, more letters extend the prefix (cycling through
    // rows with the same letter is covered by the `list` unit tests); a prefix that matches nothing stays put.
    keys(cx, "e");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("edit"), "typeahead");
    keys(cx, "c o");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("edit"), "`eco` matches nothing");

    // Submenu: Right opens it with focus and its first row highlighted, Left closes it.
    keys(cx, "home down down");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("edit"));
    keys(cx, "right");
    assert_eq!(open_ids(cx).len(), 2);
    let sub = cx.update(|_, cx| menu.read(cx).submenu().cloned()).expect("submenu open");
    assert_eq!(highlighted(cx, &sub).as_deref(), Some("rename"));
    keys(cx, "down");
    assert_eq!(highlighted(cx, &sub).as_deref(), Some("duplicate"));
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("edit"), "keys go to the submenu");
    keys(cx, "left");
    assert_eq!(open_ids(cx).len(), 1);
    keys(cx, "up");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("open"), "focus is back on the root level");

    // Selecting from the submenu closes the whole menu, then runs the item.
    keys(cx, "down enter down enter");
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["menu:Programmatic", "select:duplicate"]);
    assert!(cx.update(|window, _| field_focus.is_focused(window)), "focus returns to the field");
}

#[gpui::test]
fn menu_checkbox_escape_and_tab(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let menu = open_test_menu(&mut h, &log);
    keys(&mut h.cx, "w space");
    assert_eq!(&*log.borrow(), &["menu:Programmatic", "wrap:false"]);
    assert!(open_ids(&mut h.cx).is_empty());
    drop(menu);

    log.borrow_mut().clear();
    open_test_menu(&mut h, &log);
    keys(&mut h.cx, "escape");
    assert!(open_ids(&mut h.cx).is_empty());
    assert_eq!(&*log.borrow(), &["menu:Escape"]);

    log.borrow_mut().clear();
    open_test_menu(&mut h, &log);
    keys(&mut h.cx, "tab");
    assert!(open_ids(&mut h.cx).is_empty(), "Tab closes the menu");
}

#[gpui::test]
fn menu_default_open_submenu_opens_like_a_pointer_open(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let anchor = h.page.read_with(&h.cx, |page, _| page.anchor.clone());
    let items = vec![
        MenuItem::action("copy", "Copy path"),
        MenuItem::submenu("edit", "Edit", vec![MenuItem::action("rename", "Rename"), MenuItem::action("duplicate", "Duplicate")])
            .default_open(true),
    ];
    let (_, menu) = h.cx.update(|window, cx| open_menu(anchor, items, MenuOptions::default(), window, cx)).expect("menu opens");
    draw(&mut h.cx);
    let cx = &mut h.cx;
    assert_eq!(open_ids(cx).len(), 2, "the submenu opened after the root showed");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("edit"));
    let sub = cx.update(|_, cx| menu.read(cx).submenu().cloned()).expect("submenu open");
    assert_eq!(highlighted(cx, &sub), None, "submenu rows start unhighlighted");
    keys(cx, "up");
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("copy"), "focus stays on the root level");
    assert_eq!(open_ids(cx).len(), 1, "moving off the row closes the submenu");
}

#[gpui::test]
fn menu_pointer_hover_and_click(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let menu = open_test_menu(&mut h, &log);
    let cx = &mut h.cx;
    // A press on the trigger is not outside (the trigger toggles the menu itself).
    let trigger = center(cx, "trigger");
    click(cx, trigger);
    assert_eq!(open_ids(cx).len(), 1);
    // Rows are 36px in an 8px-padded tray below the trigger (top 20 + 40 + 6 gap): row 2 ("Open") is at y ≈ 66+8+90.
    let row = point(px(80.), px(66. + 8. + 36. * 2. + 18.));
    cx.simulate_mouse_move(row, None, Default::default());
    draw(cx);
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("open"));
    click(cx, row);
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["menu:Programmatic", "select:open"]);
}

/// Panel glass wraps a menu's surface (its drops sit beside it): the menu keeps its bounds, and a press inside it is
/// still inside (no outside-press close) and picks the row.
#[gpui::test]
fn glass_menu_keeps_its_bounds_and_pointer(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let menu = open_test_menu(&mut h, &log);
    let cx = &mut h.cx;
    let solid = cx.debug_bounds("hz-menu").expect("menu painted");
    cx.update(|_, cx| horizon_core::Theme::set_panel_glass(true, cx));
    draw(cx);
    assert!(cx.update(|_, cx| horizon_core::ActiveTheme::theme(cx).panels.glass));
    assert_eq!(cx.debug_bounds("hz-menu"), Some(solid));
    let row = point(px(80.), px(66. + 8. + 36. * 2. + 18.));
    cx.simulate_mouse_move(row, None, Default::default());
    draw(cx);
    assert_eq!(highlighted(cx, &menu).as_deref(), Some("open"));
    click(cx, row);
    assert_eq!(&*log.borrow(), &["menu:Programmatic", "select:open"]);
}

#[gpui::test]
fn outside_press_and_nested_overlays(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let anchor = h.page.read_with(&h.cx, |page, _| page.anchor.clone());
    let cx = &mut h.cx;

    let first = panel(cx, "first", 200.);
    let first_inner = cx.update(|_, cx| first.read(cx).inner.clone());
    let a = cx
        .update(|window, cx| {
            overlay::open(Overlay::anchored(&anchor, first.clone()).keep_open_on(&anchor).on_close(recorder(&log, "first")), window, cx)
        })
        .unwrap();
    draw(cx);
    // A second layer anchored inside the first (a select inside a popover).
    let second = panel(cx, "second", 120.);
    let b = cx
        .update(|window, cx| overlay::open(Overlay::anchored(&first_inner, second.clone()).on_close(recorder(&log, "second")), window, cx))
        .unwrap();
    draw(cx);
    assert_eq!(open_ids(cx), vec![a, b]);

    // Inside the top layer: nothing closes.
    let inside_second = center(cx, "second");
    click(cx, inside_second);
    assert_eq!(open_ids(cx), vec![a, b]);

    // Inside the first layer but outside the second: only the second closes.
    let first_bounds = cx.debug_bounds("first").unwrap();
    click(cx, first_bounds.bottom_right() - point(px(5.), px(5.)));
    assert_eq!(open_ids(cx), vec![a]);
    assert_eq!(&*log.borrow(), &["second:OutsidePress"]);

    // The trigger is not outside for the first layer.
    let trigger = center(cx, "trigger");
    click(cx, trigger);
    assert_eq!(open_ids(cx), vec![a]);

    // Reopen the nested layer: Escape closes the top one only, then the next.
    let b = cx.update(|window, cx| overlay::open(Overlay::anchored(&first_inner, second.clone()), window, cx)).unwrap();
    draw(cx);
    assert_eq!(open_ids(cx), vec![a, b]);
    keys(cx, "escape");
    assert_eq!(open_ids(cx), vec![a]);
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty());

    // A press anywhere outside closes every layer above it in one go, top first in the log.
    log.borrow_mut().clear();
    let a = cx.update(|window, cx| overlay::open(Overlay::anchored(&anchor, first.clone()).on_close(recorder(&log, "first")), window, cx)).unwrap();
    draw(cx);
    cx.update(|window, cx| overlay::open(Overlay::anchored(&first_inner, second.clone()).on_close(recorder(&log, "second")), window, cx));
    draw(cx);
    click(cx, point(px(700.), px(500.)));
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["second:Programmatic", "first:OutsidePress"]);
    let _ = a;
}

#[gpui::test]
fn toaster_slot_is_outside_the_layer_stack(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let anchor = h.page.read_with(&h.cx, |page, _| page.anchor.clone());
    let cx = &mut h.cx;
    let toaster = panel(cx, "toaster", 100.);
    let mounted = cx.update(|window, cx| overlay::mount_toaster(toaster.clone(), ToasterCorner::BottomRight, window, cx));
    draw(cx);
    assert!(mounted && open_ids(cx).is_empty(), "the toaster is not a layer");
    // 800×600 window, 16px inset.
    assert_eq!(cx.debug_bounds("toaster").expect("toaster painted").origin, point(px(684.), px(484.)));

    let popover = panel(cx, "popover", 120.);
    let open = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            overlay::open(Overlay::anchored(&anchor, popover.clone()).on_close(recorder(&log, "popover")), window, cx)
        })
        .unwrap()
    };
    let a = open(cx);
    draw(cx);
    // A press on the toaster is not outside the popover.
    let on_toaster = center(cx, "toaster");
    click(cx, on_toaster);
    assert_eq!(open_ids(cx), vec![a]);
    // Escape closes the popover and leaves the toaster.
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty());
    assert!(cx.debug_bounds("toaster").is_some(), "Escape never closes the toaster");
    // An outside press elsewhere still closes the popover.
    open(cx);
    draw(cx);
    click(cx, point(px(400.), px(300.)));
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["popover:Escape", "popover:OutsidePress"]);
    assert!(cx.debug_bounds("toaster").is_some());

    cx.update(overlay::unmount_toaster);
    draw(cx);
    assert!(cx.debug_bounds("toaster").is_none());
}

#[gpui::test]
fn modal_traps_focus_and_returns_it(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let field_focus = h.page.read_with(&h.cx, |page, cx| page.field.read(cx).focus_handle(cx));
    let cx = &mut h.cx;
    cx.update(|window, cx| field_focus.focus(window, cx));
    draw(cx);

    // A dialog with two fields.
    let (one, two) = cx.update(|window, cx| {
        (cx.new(|cx| TextField::new("one", window, cx)), cx.new(|cx| TextField::new("two", window, cx)))
    });
    let dialog = panel(cx, "dialog", 300.);
    cx.update(|_, cx| dialog.update(cx, |dialog, _| dialog.children = vec![one.clone().into(), two.clone().into()]));
    let focus_one = cx.update(|_, cx| one.read(cx).focus_handle(cx));
    let focus_two = cx.update(|_, cx| two.read(cx).focus_handle(cx));
    cx.update(|window, cx| overlay::open(Overlay::modal(dialog.clone()).focus(&focus_one).on_close(recorder(&log, "dialog")), window, cx));
    draw(cx);
    assert!(cx.update(|window, _| focus_one.is_focused(window)));

    keys(cx, "tab");
    assert!(cx.update(|window, _| focus_two.is_focused(window)));
    keys(cx, "tab");
    assert!(cx.update(|window, _| focus_one.is_focused(window)), "Tab cycles inside the modal");
    keys(cx, "shift-tab");
    assert!(cx.update(|window, _| focus_two.is_focused(window)));

    // The scrim swallows presses: the page field under it does not take focus, the press closes the modal.
    let field = cx.debug_bounds("trigger").unwrap().center();
    click(cx, field);
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["dialog:OutsidePress"]);
    assert!(cx.update(|window, _| field_focus.is_focused(window)), "focus returns to where it was");

    // Escape closes it too (a text field with nothing to clear lets Escape through).
    log.borrow_mut().clear();
    cx.update(|window, cx| overlay::open(Overlay::modal(dialog.clone()).focus(&focus_one).on_close(recorder(&log, "dialog")), window, cx));
    draw(cx);
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["dialog:Escape"]);
    assert!(cx.update(|window, _| field_focus.is_focused(window)));
}

#[gpui::test]
fn modal_top_offset_centres_the_panel_a_viewport_fraction_down(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let palette = panel(&mut h.cx, "palette", 200.);
    let cx = &mut h.cx;
    cx.update(|window, cx| overlay::open(Overlay::modal(palette).modal_placement(ModalPlacement::TopOffset(0.18)), window, cx));
    draw(cx);
    let bounds = cx.debug_bounds("palette").expect("palette painted");
    // 800×600 window: top at 18% of 600 = 108, centred: (800 - 200) / 2 = 300.
    assert_eq!(bounds.origin, point(px(300.), px(108.)));
}

#[gpui::test]
fn text_field_typing_submit_and_clear(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log: Log = Rc::default();
    let field = h.cx.update(|window, cx| {
        let (change, submit, clear) = (log.clone(), log.clone(), log.clone());
        cx.new(|cx| {
            TextField::new("typing", window, cx)
                .default_value("ab")
                .clearable(true)
                .on_change(move |value, _, _| change.borrow_mut().push(format!("change:{value}")))
                .on_submit(move |value, _, _| submit.borrow_mut().push(format!("submit:{value}")))
                .on_clear(move |_, _| clear.borrow_mut().push("clear".into()))
        })
    });
    h.page.update(&mut h.cx, |page, cx| {
        page.field = field.clone();
        cx.notify();
    });
    let cx = &mut h.cx;
    draw(cx);
    assert_eq!(text(cx, &field), "ab");

    let focus = cx.update(|_, cx| field.read(cx).focus_handle(cx));
    cx.update(|window, cx| focus.focus(window, cx));
    draw(cx);
    cx.simulate_input("cd");
    draw(cx);
    assert_eq!(text(cx, &field), "abcd");
    assert_eq!(log.borrow().last().map(String::as_str), Some("change:abcd"));

    keys(cx, "backspace");
    assert_eq!(log.borrow().last().map(String::as_str), Some("change:abc"));
    keys(cx, "enter");
    assert_eq!(log.borrow().last().map(String::as_str), Some("submit:abc"));

    // Controlled update: no change event comes back.
    let before = log.borrow().len();
    cx.update(|window, cx| field.update(cx, |field, cx| field.set_value("set", window, cx)));
    draw(cx);
    assert_eq!(log.borrow().len(), before);
    assert_eq!(text(cx, &field), "set");

    // The clear button empties the field, reports the change and the clear, keeps focus in the field.
    let clear = center(cx, "hz-field-clear");
    click(cx, clear);
    assert_eq!(text(cx, &field), "");
    assert_eq!(&log.borrow()[before..], &["change:".to_string(), "clear".to_string()]);
    assert!(cx.debug_bounds("hz-field-clear").is_none(), "no clear button while empty");
    assert!(cx.update(|window, cx| field.read(cx).is_focused(window, cx)));
}

/// The field's value, checked against the editor's text.
fn text(cx: &mut VisualTestContext, field: &Entity<TextField>) -> SharedString {
    let (value, editor) = cx.update(|_, cx| (field.read(cx).value(), field.read(cx).input().read(cx).value()));
    assert_eq!(value, editor, "the field's value follows its editor");
    value
}

#[gpui::test]
fn tooltip_delay_skip_and_pass_through(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let cx = &mut h.cx;
    let visible = |cx: &mut VisualTestContext| cx.update(|window, cx| overlay::tooltip_visible(window, cx));
    let trigger = center(cx, "tip-trigger");
    let away = point(px(700.), px(500.));

    cx.simulate_mouse_move(trigger, None, Default::default());
    draw(cx);
    assert!(!visible(cx), "not before the delay");
    cx.executor().advance_clock(Duration::from_millis(399));
    draw(cx);
    assert!(!visible(cx));
    cx.executor().advance_clock(Duration::from_millis(1));
    draw(cx);
    assert!(visible(cx), "shown after 400 ms");

    // The bubble never takes the pointer: it overlaps the field above the trigger, and a press there still focuses
    // the field.
    let bubble = cx.debug_bounds("hz-tooltip").expect("bubble painted");
    let field = h.page.read_with(cx, |page, _| page.field.clone());
    let field_bounds = cx.debug_bounds("hz-field-well").expect("field painted");
    let overlap = point(bubble.center().x, bubble.top() + px(2.));
    assert!(field_bounds.contains(&overlap), "the bubble overlaps the field in this layout: {bubble:?} {field_bounds:?}");
    cx.simulate_click(overlap, Default::default());
    draw(cx);
    assert!(cx.update(|window, cx| field.read(cx).is_focused(window, cx)), "the press went through the bubble");

    cx.simulate_mouse_move(away, None, Default::default());
    draw(cx);
    assert!(!visible(cx), "hidden when the pointer leaves");

    // Back within the skip window: shown at once.
    cx.simulate_mouse_move(trigger, None, Default::default());
    draw(cx);
    assert!(visible(cx), "no delay right after another tooltip");

    // A press on the trigger hides it.
    click(cx, trigger);
    assert!(!visible(cx));
}

/// Records the text style it renders under.
struct StyleProbe(Rc<RefCell<Option<(SharedString, gpui::Hsla)>>>);

impl Render for StyleProbe {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let style = window.text_style();
        *self.0.borrow_mut() = Some((style.font_family, style.color));
        div().size(px(40.))
    }
}

#[gpui::test]
fn overlay_layers_render_with_the_window_base_text_style(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let anchor = h.page.read_with(&h.cx, |page, _| page.anchor.clone());
    let cx = &mut h.cx;
    let seen = Rc::new(RefCell::new(None));
    let probe = cx.update(|_, cx| cx.new(|_| StyleProbe(seen.clone())));
    cx.update(|window, cx| overlay::open(Overlay::anchored(&anchor, probe), window, cx));
    draw(cx);
    let (sans, fg) = cx.update(|_, cx| {
        use horizon_core::ActiveTheme;
        (cx.theme().font.sans.clone(), cx.theme().color.fg)
    });
    assert_eq!(seen.borrow().clone(), Some((sans, fg)), "a layer inherits the frame's sans family and fg");
}
