//! Behaviour of the action components through a real window root on GPUI's test platform: pointer and keyboard in,
//! observable values, focus and overlays out.

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, InputEvent, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
    ParentElement, Point, Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, WindowBounds,
    WindowOptions, div, point, px, size,
};
use horizon_actions::prelude::*;
use horizon_core::infra::overlay;
use horizon_core::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use std::cell::RefCell;
use std::rc::Rc;

type Log = Rc<RefCell<Vec<String>>>;
type Build = Box<dyn Fn(&mut Window, &mut Context<Host>) -> AnyElement>;

/// The page: whatever the test builds, at the window origin, plus a trailing button (`after`, logs "after") to see
/// where Tab goes after a group.
struct Host {
    build: Build,
    log: Log,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .child((self.build)(window, cx))
            .child({
                let log = self.log.clone();
                Button::new("after", "After").on_click(move |_, _, _| log.borrow_mut().push("after".into()))
            })
    }
}

fn setup(
    cx: &mut TestAppContext,
    log: &Log,
    build: impl Fn(&mut Window, &mut Context<Host>) -> AnyElement + 'static,
) -> (Entity<Host>, VisualTestContext) {
    let log = log.clone();
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light), cx));
    let mut host = None;
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(900.), px(600.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let entity = cx.new(|_| Host { build: Box::new(build), log });
            host = Some(entity.clone());
            infra::window_root(entity.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    (host.unwrap(), cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn center(cx: &mut VisualTestContext, selector: &'static str) -> Point<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted")).center()
}

fn click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_click(at, Default::default());
    draw(cx);
}

/// A full key press (GPUI clicks on Enter/Space key-up; `simulate_keystrokes` sends key-downs only).
fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    draw(cx);
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

/// Drops focus (a click focuses the control it hits), so the next Tab starts from the top.
fn blur(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.blur(cx));
    draw(cx);
}

fn tab(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
}

fn tagged(name: &'static str, element: impl IntoElement) -> AnyElement {
    div().flex_none().debug_selector(move || name.into()).child(element).into_any_element()
}

fn logger(log: &Log, name: &'static str) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let log = log.clone();
    move |value, _, _| log.borrow_mut().push(format!("{name}:{value}"))
}

#[gpui::test]
fn key_toggles_uncontrolled_and_reports(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        tagged("key", Key::new("note", IconName::StickyNote).label("Note").on_pressed_change(logger(&l, "note")))
    });
    let at = center(&mut cx, "key");
    click(&mut cx, at);
    click(&mut cx, at);
    assert_eq!(*log.borrow(), ["note:true", "note:false"], "the key keeps its own value and flips it");
}

#[gpui::test]
fn key_controlled_shows_the_owner_value(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    // The owner never updates `pressed`: each click asks for `true` again.
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        tagged("key", Key::new("note", IconName::StickyNote).pressed(false).on_pressed_change(logger(&l, "note")))
    });
    let at = center(&mut cx, "key");
    click(&mut cx, at);
    click(&mut cx, at);
    assert_eq!(*log.borrow(), ["note:true", "note:true"]);
}

#[gpui::test]
fn disabled_key_ignores_clicks_and_takes_no_focus(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        let l = l.clone();
        tagged("key", Key::new("grid", IconName::Grid).disabled(true).on_click(move |_, _, _| l.borrow_mut().push("click".into())))
    });
    let at = center(&mut cx, "key");
    click(&mut cx, at);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["after"], "Tab skips the disabled key");
}

/// A toolbar of three keys (the middle one disabled), a search and a fourth key; each item clicks into the log.
fn toolbar(log: &Log) -> impl Fn(&mut Window, &mut Context<Host>) -> AnyElement + 'static {
    let log = log.clone();
    move |_, _| {
        let entry = |name: &'static str| {
            let log = log.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut App| log.borrow_mut().push(name.into())
        };
        let open = log.clone();
        Toolbar::new("tools")
            .child(Key::new("select", IconName::Pointer).on_click(entry("select")))
            .child(Key::new("text", IconName::Type).disabled(true).on_click(entry("text")))
            .child(Key::new("note", IconName::StickyNote).on_click(entry("note")))
            .child(ToolbarSeparator::new())
            .child(ToolbarSearch::new("search").width(120.).on_open(move |_, _| open.borrow_mut().push("search".into())))
            .child(Key::new("zoom", IconName::ZoomIn).on_click(entry("zoom")))
            .into_any_element()
    }
}

/// Toolbar geometry: tray padding 8, keys 40 with gap 8, separator 2, search 120.
fn toolbar_item(index: usize) -> Point<gpui::Pixels> {
    let x = [28., 76., 124., 0., 222., 310.][index];
    point(px(x), px(28.))
}

#[gpui::test]
fn toolbar_is_one_tab_stop_with_arrow_keys(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (_, mut cx) = setup(cx, &log, toolbar(&log));
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["select"], "Tab enters the toolbar on its first key");

    // Right skips the disabled key, reaches the search, wraps from the last key back to the first.
    keys(&mut cx, "right");
    press(&mut cx, "enter");
    keys(&mut cx, "right");
    press(&mut cx, "space");
    keys(&mut cx, "right right");
    press(&mut cx, "enter");
    keys(&mut cx, "left");
    press(&mut cx, "enter");
    keys(&mut cx, "end");
    press(&mut cx, "enter");
    keys(&mut cx, "home");
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["select", "note", "search", "select", "zoom", "zoom", "select"]);

    // One tab stop: Tab leaves the toolbar; Shift-Tab comes back to the item focused last.
    keys(&mut cx, "right");
    tab(&mut cx);
    log.borrow_mut().clear();
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["after"], "Tab leaves the toolbar");
    cx.update(|window, cx| window.focus_prev(cx));
    draw(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["after", "note"], "Shift-Tab returns to the item focused last");
}

#[gpui::test]
fn toolbar_items_click(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (_, mut cx) = setup(cx, &log, toolbar(&log));
    for index in [0, 1, 2, 4, 5] {
        click(&mut cx, toolbar_item(index));
    }
    assert_eq!(*log.borrow(), ["select", "note", "search", "zoom"], "the disabled key is inert");
}

#[gpui::test]
fn disabled_search_does_not_open(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        let l = l.clone();
        tagged("search", ToolbarSearch::new("search").disabled(true).on_open(move |_, _| l.borrow_mut().push("open".into())))
    });
    let at = center(&mut cx, "search");
    click(&mut cx, at);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["after"], "not a tab stop, never opens");
}

#[gpui::test]
fn link_href_opens_only_allowlisted_urls(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let (_, mut cx) = setup(cx, &log, |_, _| {
        div()
            .flex()
            .flex_col()
            .child(tagged("local", Link::new("local", "Local").href("/Applications/Calculator.app")))
            .child(tagged("anchor", Link::new("anchor", "Anchor").href("#")))
            .child(tagged("web", Link::new("web", "Web").href("https://example.com")))
            .child(tagged("unchecked", Link::new("unchecked", "Unchecked").href_unchecked("file:///tmp/x")))
            .into_any_element()
    });
    for (selector, opened) in
        [("local", None), ("anchor", None), ("web", Some("https://example.com")), ("unchecked", Some("file:///tmp/x"))]
    {
        let at = center(&mut cx, selector);
        click(&mut cx, at);
        assert_eq!(cx.opened_url().as_deref(), opened, "{selector}");
    }
}

/// A controlled segmented control: the host stores the value and logs every change.
struct Segmented {
    value: SharedString,
    log: Log,
}

fn segmented_host(cx: &mut TestAppContext, controlled: bool) -> (Log, Entity<Host>, VisualTestContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let state: Rc<RefCell<Option<Entity<Segmented>>>> = Rc::default();
    let (host, cx) = setup(cx, &log, move |_, cx| {
        let model = state.borrow_mut().get_or_insert_with(|| cx.new(|_| Segmented { value: "split".into(), log: l.clone() })).clone();
        let options = [
            SegmentedOption::new("code", "Code"),
            SegmentedOption::new("split", "Split"),
            SegmentedOption::new("off", "Off").disabled(true),
            SegmentedOption::new("preview", "Preview"),
        ];
        let control = SegmentedControl::new("view", options);
        let control = if controlled {
            let value = model.read(cx).value.clone();
            control.value(value).on_value_change(move |next, _, cx| {
                model.update(cx, |model, cx| {
                    model.log.borrow_mut().push(next.to_string());
                    model.value = next.clone();
                    cx.notify();
                })
            })
        } else {
            let log = model.read(cx).log.clone();
            control.default_value("split").on_value_change(move |next, _, _| log.borrow_mut().push(next.to_string()))
        };
        tagged("segmented", control)
    });
    (log, host, cx)
}

/// Item centres: track padding 3; widths from the shaped labels, so read the first item's left edge and walk right.
fn segment(cx: &mut VisualTestContext, index: usize) -> Point<gpui::Pixels> {
    let bounds = cx.debug_bounds("segmented").expect("painted");
    // Positions only need to land inside each item: Inter 12px medium labels are 28-45px plus 24px padding.
    let x = [30., 85., 130., 178.][index];
    point(bounds.origin.x + px(x), bounds.center().y)
}

fn segmented_clicks(cx: &mut TestAppContext, controlled: bool) {
    let (log, _, mut cx) = segmented_host(cx, controlled);
    let code = segment(&mut cx, 0);
    click(&mut cx, code);
    click(&mut cx, code);
    let off = segment(&mut cx, 2);
    click(&mut cx, off);
    let split = segment(&mut cx, 1);
    click(&mut cx, split);
    assert_eq!(*log.borrow(), ["code", "split"], "re-selecting and disabled options report nothing");
}

#[gpui::test]
fn segmented_uncontrolled_click_selects_and_reports_once(cx: &mut TestAppContext) {
    segmented_clicks(cx, false);
}

#[gpui::test]
fn segmented_controlled_click_selects_and_reports_once(cx: &mut TestAppContext) {
    segmented_clicks(cx, true);
}

#[gpui::test]
fn segmented_roving_focus_and_keyboard_selection(cx: &mut TestAppContext) {
    let (log, _, mut cx) = segmented_host(cx, true);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert!(log.borrow().is_empty(), "Tab lands on the selected item; Enter on it changes nothing");
    keys(&mut cx, "right");
    assert!(log.borrow().is_empty(), "arrows move focus, not the selection");
    press(&mut cx, "space");
    assert_eq!(*log.borrow(), ["preview"], "the disabled option is skipped");
    keys(&mut cx, "right");
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["preview", "code"], "arrows wrap");
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["preview", "code", "after"], "one tab stop");
}

#[gpui::test]
fn toggle_button_flips_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        div()
            .flex()
            .child(tagged("wrap", ToggleButton::new("wrap", "Wrap").default_pressed(true).on_pressed_change(logger(&l, "wrap"))))
            .child(tagged("off", ToggleButton::new("off", "Off").disabled(true).on_pressed_change(logger(&l, "off"))))
            .into_any_element()
    });
    let at = center(&mut cx, "wrap");
    click(&mut cx, at);
    blur(&mut cx);
    tab(&mut cx);
    press(&mut cx, "space");
    let off = center(&mut cx, "off");
    click(&mut cx, off);
    assert_eq!(*log.borrow(), ["wrap:false", "wrap:true"]);
}

#[gpui::test]
fn link_activates_its_handler(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        let l = l.clone();
        tagged("link", Link::new("docs", "Open documentation").on_click(move |_, _, _| l.borrow_mut().push("docs".into())))
    });
    let at = center(&mut cx, "link");
    click(&mut cx, at);
    blur(&mut cx);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["docs", "docs"]);
}

#[gpui::test]
fn split_button_main_click_and_menu(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        let (main, deploy) = (l.clone(), l.clone());
        tagged(
            "split",
            SplitButton::new("run", "Run tests")
                .on_click(move |_, _, _| main.borrow_mut().push("main".into()))
                .menu([
                    SplitMenuItem::new("Run tests").shortcut("⌘R"),
                    SplitMenuItem::new("Deploy").on_select(move |_, _| deploy.borrow_mut().push("deploy".into())),
                ]),
        )
    });
    let bounds = cx.debug_bounds("split").expect("painted");
    click(&mut cx, point(bounds.origin.x + px(20.), bounds.center().y));
    assert_eq!(*log.borrow(), ["main"]);
    assert!(cx.update(|window, cx| overlay::open_ids(window, cx).is_empty()), "the main half opens nothing");

    let chevron = point(bounds.right() - px(12.), bounds.center().y);
    click(&mut cx, chevron);
    assert_eq!(cx.update(|window, cx| overlay::open_ids(window, cx).len()), 1, "the chevron opens the menu");
    click(&mut cx, chevron);
    assert!(cx.update(|window, cx| overlay::open_ids(window, cx).is_empty()), "and toggles it closed");

    // Keyboard: Tab to the main half, Tab to the chevron, Enter opens with the first row highlighted.
    blur(&mut cx);
    tab(&mut cx);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(cx.update(|window, cx| overlay::open_ids(window, cx).len()), 1);
    keys(&mut cx, "down");
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["main", "deploy"], "selecting a row runs it and closes the menu");
    assert!(cx.update(|window, cx| overlay::open_ids(window, cx).is_empty()));
}

#[gpui::test]
fn disabled_split_button_is_inert(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        let l = l.clone();
        tagged(
            "split",
            SplitButton::new("run", "Run tests")
                .disabled(true)
                .on_click(move |_, _, _| l.borrow_mut().push("main".into()))
                .menu([SplitMenuItem::new("Debug")]),
        )
    });
    let bounds = cx.debug_bounds("split").expect("painted");
    click(&mut cx, point(bounds.origin.x + px(20.), bounds.center().y));
    click(&mut cx, point(bounds.right() - px(12.), bounds.center().y));
    assert!(log.borrow().is_empty());
    assert!(cx.update(|window, cx| overlay::open_ids(window, cx).is_empty()));
}

#[gpui::test]
fn button_group_keeps_its_buttons_working(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let l = log.clone();
    let (_, mut cx) = setup(cx, &log, move |_, _| {
        let entry = |name: &'static str| {
            let log = l.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut App| log.borrow_mut().push(name.into())
        };
        tagged(
            "group",
            ButtonGroup::new("range")
                .attached(true)
                .child(Button::new("day", "Day").on_click(entry("day")))
                .child(Button::new("week", "Week").on_click(entry("week"))),
        )
    });
    let bounds = cx.debug_bounds("group").expect("painted");
    click(&mut cx, point(bounds.origin.x + px(10.), bounds.center().y));
    click(&mut cx, point(bounds.right() - px(10.), bounds.center().y));
    blur(&mut cx);
    tab(&mut cx);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(*log.borrow(), ["day", "week", "week"]);
}
