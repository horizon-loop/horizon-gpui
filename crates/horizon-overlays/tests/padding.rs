//! Padding rules (skills/horizon-gpui/references/padding.md) on the painted menu tray of DropdownMenu and ContextMenu:
//! the tray pads its rows the same on every side and the first and last rows follow its 16px corners.

use gpui::{
    AppContext, Bounds, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Render, Styled,
    TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use horizon_core::audit::{PaddingRule, Shape, assert_padding};
use horizon_core::infra::overlay;
use horizon_core::prelude::*;
use horizon_core::{ThemeName, ThemeOptions, infra};
use horizon_overlays::prelude::*;

fn items() -> Vec<MenuItem> {
    vec![
        MenuItem::action("copy", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C"),
        MenuItem::action("link", "Copy link").icon(IconName::Link),
        MenuItem::action("edit", "Rename").icon(IconName::Edit),
        MenuItem::separator("sep"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true),
    ]
}

const ROWS: [&str; 4] = ["hz-list-row:copy", "hz-list-row:link", "hz-list-row:edit", "hz-list-row:delete"];

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let dropdown = DropdownMenu::new("dropdown", items()).trigger_with(|menu| {
            div().debug_selector(|| "dropdown-trigger".into()).child(
                Button::new("dropdown-button", "Actions")
                    .on_click(move |event, window, cx| menu.toggle(event.is_keyboard(), window, cx)),
            )
        });
        let context =
            ContextMenu::new("context", items()).child(div().debug_selector(|| "context-target".into()).w(px(200.)).h(px(80.)));
        div().size_full().p(px(20.)).flex().flex_col().items_start().gap(px(16.)).child(dropdown).child(context)
    }
}

fn setup(cx: &mut TestAppContext) -> VisualTestContext {
    // Reduced motion: entry animations run on wall-clock time, which the test executor does not advance.
    cx.update(|cx| infra::init(ThemeOptions::new(ThemeName::Light).reduced_motion(true), cx));
    let window = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(1000.), px(800.))))),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let page = cx.new(|_| Page);
            infra::window_root(page.into(), window, cx)
        })
        .unwrap()
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    draw(&mut cx);
    cx
}

fn draw(cx: &mut VisualTestContext) {
    for _ in 0..2 {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("`{selector}` is not painted"))
}

/// Tray `p-2` (8) around 36px rows of `radius.key` (8): uniform, rows never further apart than the edge (the
/// separator is a group break), and the corner rows' 8 = tray 16 − 8.
fn audit_menu(cx: &mut VisualTestContext, name: &str) {
    assert_eq!(cx.update(|window, cx| overlay::open_ids(window, cx)).len(), 1, "`{name}` is open");
    let (tray_radius, row_radius) = cx.update(|_, cx| (cx.theme().radius.tray, cx.theme().radius.key));
    let tray = Shape::new(bounds(cx, "hz-menu"), tray_radius);
    let rows: Vec<_> = ROWS.into_iter().map(|row| Shape::new(bounds(cx, row), row_radius)).collect();
    assert_padding(name, tray, &rows, PaddingRule::uniform());
}

#[gpui::test]
fn dropdown_menu_tray_pads_evenly_and_rows_follow_its_corners(cx: &mut TestAppContext) {
    let mut cx = setup(cx);
    let trigger = bounds(&mut cx, "dropdown-trigger").center();
    cx.simulate_click(trigger, Default::default());
    draw(&mut cx);
    audit_menu(&mut cx, "DropdownMenu");
}

#[gpui::test]
fn context_menu_tray_pads_evenly_and_rows_follow_its_corners(cx: &mut TestAppContext) {
    let mut cx = setup(cx);
    let at = bounds(&mut cx, "context-target").origin + point(px(40.), px(30.));
    cx.simulate_mouse_down(at, MouseButton::Right, Default::default());
    cx.simulate_event(gpui::MouseUpEvent { button: MouseButton::Right, position: at, modifiers: Default::default(), click_count: 1 });
    draw(&mut cx);
    audit_menu(&mut cx, "ContextMenu");
}
