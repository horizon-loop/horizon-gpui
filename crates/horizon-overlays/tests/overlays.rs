//! Behaviour of the overlay components through a real window root on GPUI's test platform: keys, clicks and pointer
//! moves in; open layers, focus and callbacks out.

use gpui::{
    App, AppContext, Bounds, Context, Entity, Focusable, InputEvent, InteractiveElement, IntoElement, KeyDownEvent,
    KeyUpEvent, Keystroke, MouseButton, ParentElement, Point, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::infra::overlay::{self, OverlayId};
use horizon_core::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use horizon_overlays::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Log = Rc<RefCell<Vec<String>>>;

struct Page {
    log: Log,
    field: Entity<TextField>,
    dialog_field: Entity<TextField>,
    palette: Entity<CommandPalette>,
    dismissible: bool,
}

fn logger(log: &Log, entry: &'static str) -> impl Fn(&mut Window, &mut App) + 'static {
    let log = log.clone();
    move |_, _| log.borrow_mut().push(entry.into())
}

fn menu_items(log: &Log) -> Vec<MenuItem> {
    vec![
        MenuItem::action("copy", "Copy path").on_select(logger(log, "select:copy")),
        MenuItem::action("link", "Copy link").disabled(true).on_select(logger(log, "select:link")),
        MenuItem::action("open", "Open in new window").on_select(logger(log, "select:open")),
        MenuItem::separator("sep"),
        MenuItem::action("delete", "Delete").danger(true).on_select(logger(log, "select:delete")),
    ]
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        let dialog_field = self.dialog_field.clone();
        let initial = dialog_field.read(cx).focus_handle(cx);
        let open_log = log.clone();
        let dialog = Dialog::new("dialog")
            .title("Rename file")
            .description("Update references in 4 files.")
            .dismissible(self.dismissible)
            .initial_focus(&initial)
            .on_open_change(move |open, _, _| open_log.borrow_mut().push(format!("dialog:{open}")))
            .body(move |_, _, _| dialog_field.clone())
            .footer(|dialog, _, _| {
                let (cancel, ok) = (dialog.clone(), dialog.clone());
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().debug_selector(|| "dialog-cancel".into()).child(
                        Button::new("cancel", "Cancel").on_click(move |_, window, cx| cancel.close(window, cx)),
                    ))
                    .child(Button::new("ok", "Rename").on_click(move |_, window, cx| ok.close(window, cx)))
            })
            .trigger_with(|dialog| {
                div()
                    .debug_selector(|| "dialog-trigger".into())
                    .child(Button::new("open-dialog", "Open dialog").on_click(move |_, window, cx| dialog.open(window, cx)))
            });
        let sheet = Sheet::new("sheet").title("Settings").body(|_, _, _| Text::new("Body")).trigger_with(|sheet| {
            div()
                .debug_selector(|| "sheet-trigger".into())
                .child(Button::new("open-sheet", "Open sheet").on_click(move |_, window, cx| sheet.open(window, cx)))
        });
        let dropdown = DropdownMenu::new("dropdown", menu_items(&log)).trigger_with(|menu| {
            div().debug_selector(|| "dropdown-trigger".into()).child(
                Button::new("dropdown-button", "Actions").on_click(move |event, window, cx| {
                    menu.toggle(event.is_keyboard(), window, cx)
                }),
            )
        });
        let context = ContextMenu::new("context", menu_items(&log))
            .child(div().debug_selector(|| "context-target".into()).w(px(200.)).h(px(80.)));
        let hover = HoverCard::new("hover", |_, _| Text::new("payments-service"))
            .trigger(div().debug_selector(|| "hover-trigger".into()).w(px(120.)).h(px(24.)));
        div()
            .size_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .child(div().w(px(300.)).child(self.field.clone()))
            .child(div().flex().gap(px(12.)).child(dialog).child(sheet).child(dropdown))
            .child(context)
            .child(hover)
            .child(self.palette.clone())
    }
}

struct Harness {
    page: Entity<Page>,
    log: Log,
    cx: VisualTestContext,
}

/// Three hundred extra items beside the defaults: the palette filters and virtualizes a realistic list.
fn palette_items(log: &Log) -> Vec<CommandItem> {
    let mut items = default_command_items();
    let select = log.clone();
    items[1] = items[1].clone().on_select(move |_, _| select.borrow_mut().push("item:RateTable.kt".into()));
    for i in 0..300 {
        items.push(
            CommandItem::new(SharedString::from(format!("g{i}")), SharedString::from(format!("module_{i}.ts")))
                .group("Generated")
                .kind(FileKind::Ts),
        );
    }
    items
}

fn setup(cx: &mut TestAppContext) -> Harness {
    // Reduced motion: entry animations run on wall-clock time, which the test executor does not advance.
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light).reduced_motion(true), cx));
    let log: Log = Rc::default();
    let mut page = None;
    let page_log = log.clone();
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(800.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let field = cx.new(|cx| TextField::new("page-field", window, cx));
            let dialog_field = cx.new(|cx| TextField::new("dialog-field", window, cx).default_value("invoice.ts"));
            let select_log = page_log.clone();
            let palette = cx.new(|cx| {
                CommandPalette::new("palette", window, cx)
                    .items(palette_items(&page_log))
                    .tabs(["All", "Files", "Symbols", "Actions", "Generated"])
                    .placeholder("Search")
                    .on_select(move |item, _, _| select_log.borrow_mut().push(format!("palette:{}", item.id())))
            });
            let entity = cx.new(|_| Page { log: page_log.clone(), field, dialog_field, palette, dismissible: true });
            page = Some(entity.clone());
            infra::window_root(entity.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    Harness { page: page.unwrap(), log, cx }
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

fn open_ids(cx: &mut VisualTestContext) -> Vec<OverlayId> {
    cx.update(|window, cx| overlay::open_ids(window, cx))
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted"))
}

fn click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
    cx.simulate_click(at, Default::default());
    draw(cx);
}

fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

/// Key down and up: GPUI activates a focused element's `on_click` on key-up.
fn press(cx: &mut VisualTestContext, key: &str) {
    let keystroke = Keystroke::parse(key).unwrap();
    cx.update(|window, cx| {
        window.dispatch_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }.to_platform_input(), cx);
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    draw(cx);
}

fn focus_page_field(h: &mut Harness) -> gpui::FocusHandle {
    let focus = h.page.read_with(&h.cx, |page, cx| page.field.read(cx).focus_handle(cx));
    h.cx.update(|window, cx| focus.focus(window, cx));
    draw(&mut h.cx);
    focus
}

fn is_focused(cx: &mut VisualTestContext, focus: &gpui::FocusHandle) -> bool {
    cx.update(|window, _| focus.is_focused(window))
}

#[gpui::test]
fn dialog_opens_traps_focus_and_returns_it(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let field = focus_page_field(&mut h);
    let dialog_focus = h.page.read_with(&h.cx, |page, cx| page.dialog_field.read(cx).focus_handle(cx));
    let log = h.log.clone();
    let cx = &mut h.cx;

    let trigger = bounds(cx, "dialog-trigger").center();
    click(cx, trigger);
    assert_eq!(open_ids(cx).len(), 1);
    assert!(cx.debug_bounds("hz-dialog").is_some(), "the panel is painted");
    assert!(is_focused(cx, &dialog_focus), "the first field takes focus");
    assert_eq!(&*log.borrow(), &["dialog:true"]);

    // Tab cycles inside the dialog (field, close, Cancel, Rename): it comes back to the field, never the page.
    let mut back_on_field = 0;
    for _ in 0..8 {
        keys(cx, "tab");
        assert!(!is_focused(cx, &field), "focus stays trapped in the dialog");
        back_on_field += is_focused(cx, &dialog_focus) as usize;
    }
    assert_eq!(back_on_field, 2, "four tab stops, cycled twice");

    // Escape closes it and focus returns to the trigger (the click focused it): Enter reopens.
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty(), "Escape closes it");
    assert_eq!(&*log.borrow(), &["dialog:true", "dialog:false"]);
    press(cx, "enter");
    assert_eq!(open_ids(cx).len(), 1, "focus went back to the trigger");

    // A footer button closes it through the handle; a scrim press closes it too.
    let cancel = bounds(cx, "dialog-cancel").center();
    click(cx, cancel);
    assert!(open_ids(cx).is_empty());
    click(cx, trigger);
    click(cx, point(px(5.), px(790.)));
    assert!(open_ids(cx).is_empty(), "a press on the scrim closes it");
    assert!(!is_focused(cx, &dialog_focus));
}

#[gpui::test]
fn non_dismissible_dialog_ignores_escape_and_scrim(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    h.page.update(&mut h.cx, |page, cx| {
        page.dismissible = false;
        cx.notify();
    });
    let cx = &mut h.cx;
    draw(cx);
    let trigger = bounds(cx, "dialog-trigger").center();
    click(cx, trigger);
    assert_eq!(open_ids(cx).len(), 1);
    keys(cx, "escape");
    assert_eq!(open_ids(cx).len(), 1, "Escape is ignored");
    click(cx, point(px(5.), px(790.)));
    assert_eq!(open_ids(cx).len(), 1, "scrim presses are ignored");
    let cancel = bounds(cx, "dialog-cancel").center();
    click(cx, cancel);
    assert!(open_ids(cx).is_empty(), "the footer still closes it");
}

#[gpui::test]
fn sheet_sits_against_the_right_edge(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let cx = &mut h.cx;
    let trigger = bounds(cx, "sheet-trigger").center();
    click(cx, trigger);
    cx.executor().advance_clock(Duration::from_millis(400));
    draw(cx);
    let panel = bounds(cx, "hz-dialog");
    assert_eq!(panel.right(), px(1000.), "against the right edge: {panel:?}");
    assert_eq!(panel.size.width, px(420.));
    assert_eq!(panel.size.height, px(800.), "full height");
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty());
}

/// Panel glass wraps the dialog's surface (its drops sit beside it): the dialog stays centred at its size and the
/// sheet against its edge, and the footer still closes it.
#[gpui::test]
fn glass_dialog_and_sheet_keep_their_placement(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let cx = &mut h.cx;
    let trigger = bounds(cx, "dialog-trigger").center();
    click(cx, trigger);
    let solid = bounds(cx, "hz-dialog");
    keys(cx, "escape");
    cx.update(|_, cx| horizon_core::Theme::set_panel_glass(true, cx));
    click(cx, trigger);
    assert_eq!(bounds(cx, "hz-dialog"), solid);
    let cancel = bounds(cx, "dialog-cancel").center();
    click(cx, cancel);
    assert!(open_ids(cx).is_empty());

    let sheet = bounds(cx, "sheet-trigger").center();
    click(cx, sheet);
    let panel = bounds(cx, "hz-dialog");
    assert_eq!((panel.right(), panel.size.width, panel.size.height), (px(1000.), px(420.), px(800.)), "{panel:?}");
}

#[gpui::test]
fn dropdown_menu_keyboard_and_focus_return(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log = h.log.clone();
    let cx = &mut h.cx;
    // Focus the trigger from the keyboard and open with Enter: the first row starts highlighted.
    let trigger = bounds(cx, "dropdown-trigger");
    click(cx, trigger.center());
    assert_eq!(open_ids(cx).len(), 1, "a click opens it");
    click(cx, trigger.center());
    assert!(open_ids(cx).is_empty(), "a click on the trigger toggles it closed");

    press(cx, "enter");
    assert_eq!(open_ids(cx).len(), 1, "Enter on the focused trigger opens it");
    keys(cx, "down enter");
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["select:open"], "opened from the keyboard on Copy path, Down skips the disabled row");

    // Focus went back to the trigger: Enter opens the menu again; End + Enter picks the last row.
    press(cx, "enter");
    assert_eq!(open_ids(cx).len(), 1);
    keys(cx, "end enter");
    assert_eq!(&*log.borrow(), &["select:open", "select:delete"]);

    // Escape closes without selecting.
    press(cx, "enter");
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty());
    assert_eq!(log.borrow().len(), 2);
}

#[gpui::test]
fn context_menu_opens_at_the_pointer(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let log = h.log.clone();
    let cx = &mut h.cx;
    let target = bounds(cx, "context-target");
    let at = target.origin + point(px(40.), px(30.));
    cx.simulate_mouse_down(at, MouseButton::Right, Default::default());
    cx.simulate_event(gpui::MouseUpEvent { button: MouseButton::Right, position: at, modifiers: Default::default(), click_count: 1 });
    draw(cx);
    assert_eq!(open_ids(cx).len(), 1);

    // The tray's top-left corner is the pointer: its first row (8px tray padding, 36px rows) is right below it.
    let first_row = at + point(px(60.), px(8. + 18.));
    let left_of_menu = at + point(px(-6.), px(8. + 18.));
    cx.simulate_mouse_move(left_of_menu, None, Default::default());
    draw(cx);
    click(cx, first_row);
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["select:copy"]);

    // A left click outside closes it without selecting.
    cx.simulate_mouse_down(at, MouseButton::Right, Default::default());
    draw(cx);
    click(cx, point(px(900.), px(700.)));
    assert!(open_ids(cx).is_empty());
    assert_eq!(log.borrow().len(), 1);
}

#[gpui::test]
fn hover_card_opens_after_delay_and_stays_while_hovered(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let cx = &mut h.cx;
    let trigger = bounds(cx, "hover-trigger").center();
    cx.simulate_mouse_move(trigger, None, Default::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(399));
    draw(cx);
    assert!(open_ids(cx).is_empty(), "not before the 400 ms delay");
    cx.executor().advance_clock(Duration::from_millis(1));
    draw(cx);
    assert_eq!(open_ids(cx).len(), 1, "open after 400 ms");
    let card = bounds(cx, "hz-hover-card");
    assert!(card.top() >= bounds(cx, "hover-trigger").bottom() + px(8.), "below the trigger, 8px gap");

    // Moving onto the card keeps it open.
    cx.simulate_mouse_move(card.center(), None, Default::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    draw(cx);
    assert_eq!(open_ids(cx).len(), 1, "stays open while the pointer is on the card");

    // Leaving both closes it after 150 ms.
    cx.simulate_mouse_move(point(px(900.), px(700.)), None, Default::default());
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(149));
    draw(cx);
    assert_eq!(open_ids(cx).len(), 1);
    cx.executor().advance_clock(Duration::from_millis(1));
    draw(cx);
    assert!(open_ids(cx).is_empty(), "closed 150 ms after the pointer left");
}

fn results(cx: &mut VisualTestContext, palette: &Entity<CommandPalette>) -> Vec<String> {
    cx.update(|_, cx| palette.read(cx).results().map(|id| id.to_string()).collect())
}

fn highlighted(cx: &mut VisualTestContext, palette: &Entity<CommandPalette>) -> Option<String> {
    cx.update(|_, cx| palette.read(cx).highlighted().map(|id| id.to_string()))
}

#[gpui::test]
fn command_palette_filters_navigates_and_selects(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let field = focus_page_field(&mut h);
    let palette = h.page.read_with(&h.cx, |page, _| page.palette.clone());
    let log = h.log.clone();
    let cx = &mut h.cx;
    let input = cx.update(|_, cx| palette.read(cx).input_focus(cx));

    keys(cx, "cmd-k");
    assert_eq!(open_ids(cx).len(), 1, "⌘K opens it");
    assert!(is_focused(cx, &input), "the input takes focus");
    assert_eq!(results(cx, &palette).len(), 320, "an empty query lists everything");
    let groups: Vec<(String, usize)> =
        cx.update(|_, cx| palette.read(cx).groups().map(|(group, count)| (group.to_string(), count)).collect());
    assert_eq!(groups[..3], [("Files".into(), 7), ("Symbols".into(), 6), ("Actions".into(), 7)]);

    cx.simulate_input("rate");
    draw(cx);
    assert_eq!(results(cx, &palette), ["f2", "f7", "s3", "s2"], "fuzzy matches, best first within each group");
    assert_eq!(highlighted(cx, &palette).as_deref(), Some("f2"));

    keys(cx, "down");
    assert_eq!(highlighted(cx, &palette).as_deref(), Some("f7"));
    keys(cx, "up up");
    assert_eq!(highlighted(cx, &palette).as_deref(), Some("s2"), "Up wraps around");
    keys(cx, "down");
    assert_eq!(highlighted(cx, &palette).as_deref(), Some("f2"), "Down wraps around");

    // Tab cycles the result tabs; the query stays.
    keys(cx, "tab");
    assert_eq!(cx.update(|_, cx| palette.read(cx).tab().cloned()).as_deref(), Some("Files"));
    assert_eq!(results(cx, &palette), ["f2", "f7"]);
    keys(cx, "shift-tab");
    assert_eq!(results(cx, &palette).len(), 4);

    // Enter selects the highlighted row: the item's own callback, then the palette's; it closes, focus returns.
    keys(cx, "enter");
    assert!(open_ids(cx).is_empty());
    assert_eq!(&*log.borrow(), &["item:RateTable.kt", "palette:f2"]);
    assert!(is_focused(cx, &field), "focus returns to the page");

    // The query is kept when it reopens; no match shows the empty state.
    keys(cx, "cmd-k");
    assert_eq!(cx.update(|_, cx| palette.read(cx).query().clone()), "rate");
    cx.simulate_input("zzq");
    draw(cx);
    assert!(results(cx, &palette).is_empty());
    assert_eq!(highlighted(cx, &palette), None);
    keys(cx, "enter");
    assert_eq!(open_ids(cx).len(), 1, "Enter with no results does nothing");
    keys(cx, "escape");
    assert!(open_ids(cx).is_empty(), "Escape closes it");
}

#[gpui::test]
fn command_palette_virtualizes_and_reveals_the_highlight(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let palette = h.page.read_with(&h.cx, |page, _| page.palette.clone());
    let cx = &mut h.cx;
    keys(cx, "cmd-k");
    cx.simulate_input("module");
    draw(cx);
    assert_eq!(results(cx, &palette).len(), 300);
    let tray = bounds(cx, "hz-palette");
    assert!(tray.size.height < px(560.), "the results stop at 420px and scroll: {tray:?}");

    // End of the list by wrapping up from the first row: the highlighted row is scrolled into view and painted.
    keys(cx, "up");
    assert_eq!(highlighted(cx, &palette).as_deref(), Some("g299"));
    let rows: Vec<String> = cx.update(|_, cx| palette.read(cx).results().map(|id| id.to_string()).collect());
    assert_eq!(rows.last().map(String::as_str), Some("g299"));
    keys(cx, "enter");
    assert!(open_ids(cx).is_empty());
}

#[gpui::test]
fn command_palette_closes_on_outside_press(cx: &mut TestAppContext) {
    let mut h = setup(cx);
    let cx = &mut h.cx;
    keys(cx, "cmd-k");
    assert_eq!(open_ids(cx).len(), 1);
    let tray = bounds(cx, "hz-palette");
    // The search well (a press on a result row would select it).
    click(cx, point(tray.center().x, tray.top() + px(30.)));
    assert_eq!(open_ids(cx).len(), 1, "a press inside the tray keeps it open");
    click(cx, point(px(20.), px(20.)));
    assert!(open_ids(cx).is_empty(), "a press beside it closes it");
    keys(cx, "cmd-k");
    click(cx, point(px(500.), px(790.)));
    assert!(open_ids(cx).is_empty(), "a press on the scrim below closes it");
}
