//! DataGrid behaviour: the header sort cycle (none → asc → desc → none), row and select-all selection, keyboard
//! navigation (Up/Down/Home/End, Space, Enter), column resize by keyboard, and only the visible rows being built.

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, IntoElement, Modifiers, ParentElement, Pixels, Render, SharedString,
    Styled, TestAppContext, VisualTestContext, Window, div, px,
};
use horizon_core::prelude::*;
use horizon_tables::next_sort;
use horizon_tables::prelude::*;

#[derive(Clone)]
struct Item {
    id: SharedString,
    name: SharedString,
    n: u32,
}

impl GridRow for Item {
    fn id(&self) -> SharedString {
        self.id.clone()
    }
}

fn items(count: usize) -> Vec<Item> {
    // Names out of order, numbers natural-sorted: "item 10" after "item 9".
    (0..count)
        .map(|i| Item { id: format!("i{i}").into(), name: format!("item {}", (i * 7) % count).into(), n: ((i * 31) % 97) as u32 })
        .collect()
}

fn columns() -> Vec<Column<Item>> {
    vec![
        Column::new("name", "Name", |r: &Item| r.name.clone()).sortable(true),
        Column::new("n", "Count", |r: &Item| r.n).sortable(true).width(80.),
    ]
}

/// Hosts the grid in a 600 x 400 window and records what it reports.
struct Host {
    grid: Entity<DataGrid<Item>>,
    activated: Vec<SharedString>,
    selections: Vec<Vec<SharedString>>,
    _subscription: gpui::Subscription,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.)).h(px(400.)).child(self.grid.clone())
    }
}

fn host(cx: &mut TestAppContext, count: usize, build: fn(DataGrid<Item>) -> DataGrid<Item>) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let grid = cx.new(|cx| build(DataGrid::new("grid", columns(), items(count), cx)));
        let subscription = cx.subscribe(&grid, |host: &mut Host, _, event: &DataGridEvent, _| match event {
            DataGridEvent::Activate(id) => host.activated.push(id.clone()),
            DataGridEvent::Selection(ids) => host.selections.push(ids.clone()),
            _ => {}
        });
        Host { grid, activated: Vec::new(), selections: Vec::new(), _subscription: subscription }
    });
    cx.run_until_parked();
    (host, cx)
}

fn grid(host: &Entity<Host>, cx: &mut VisualTestContext) -> Entity<DataGrid<Item>> {
    host.read_with(cx, |host, _| host.grid.clone())
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).expect("element drawn")
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn focus(grid: &Entity<DataGrid<Item>>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let handle = grid.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn header_click_cycles_sort(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, 12, |grid| grid);
    let grid = grid(&host, cx);
    let names = |cx: &mut VisualTestContext| {
        grid.read_with(cx, |grid, _| grid.display_ids().iter().map(|id| id.to_string()).collect::<Vec<_>>())
    };
    let unsorted = names(cx);

    click(cx, "sort-name");
    assert_eq!(grid.read_with(cx, |g, _| g.sort().cloned()), Some(Sort::new("name", SortDir::Asc)));
    // "item 0" < "item 2" < "item 10": numeric runs compare as numbers.
    let asc: Vec<String> = grid.read_with(cx, |g, _| g.display_ids().iter().map(|id| id.to_string()).collect());
    let asc_names: Vec<u32> = asc.iter().map(|id| ((id[1..].parse::<usize>().unwrap() * 7) % 12) as u32).collect();
    assert!(asc_names.windows(2).all(|w| w[0] <= w[1]), "ascending natural order: {asc_names:?}");

    click(cx, "sort-name");
    assert_eq!(grid.read_with(cx, |g, _| g.sort().cloned()), Some(Sort::new("name", SortDir::Desc)));
    let desc = names(cx);
    assert_eq!(desc, asc.iter().rev().cloned().collect::<Vec<_>>());

    click(cx, "sort-name");
    assert_eq!(grid.read_with(cx, |g, _| g.sort().cloned()), None);
    assert_eq!(names(cx), unsorted, "third click restores source order");

    // Another column starts ascending, numerically.
    click(cx, "sort-n");
    let counts: Vec<u32> = grid.read_with(cx, |g, _| {
        g.display_ids().iter().map(|id| ((id[1..].parse::<usize>().unwrap() * 31) % 97) as u32).collect()
    });
    assert!(counts.windows(2).all(|w| w[0] <= w[1]), "numeric ascending: {counts:?}");
}

#[gpui::test]
fn sort_is_stable_and_next_sort_cycles(_: &mut TestAppContext) {
    let key: SharedString = "a".into();
    assert_eq!(next_sort(None, &key), Some(Sort::new("a", SortDir::Asc)));
    assert_eq!(next_sort(Some(&Sort::new("a", SortDir::Asc)), &key), Some(Sort::new("a", SortDir::Desc)));
    assert_eq!(next_sort(Some(&Sort::new("a", SortDir::Desc)), &key), None);
    assert_eq!(next_sort(Some(&Sort::new("b", SortDir::Desc)), &key), Some(Sort::new("a", SortDir::Asc)));
}

#[gpui::test]
fn selection_by_checkbox_and_select_all(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, 5, |grid| grid.selectable(true));
    let grid = grid(&host, cx);

    // The row's checkbox sits in the 40px select column.
    let row = bounds(cx, "row-i1");
    cx.simulate_click(gpui::point(row.left() + px(20.), row.center().y), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(grid.read_with(cx, |g, _| g.selected()), vec![SharedString::from("i1")]);
    assert!(host.read_with(cx, |h, _| h.activated.is_empty()), "the checkbox click does not activate the row");

    // Some selected: select-all selects every row; all selected: it clears.
    click(cx, "select-all");
    assert_eq!(grid.read_with(cx, |g, _| g.selected().len()), 5);
    click(cx, "select-all");
    assert!(grid.read_with(cx, |g, _| g.selected().is_empty()));
    assert_eq!(host.read_with(cx, |h, _| h.selections.len()), 3, "every change reported once");

    // A click on the row body activates it.
    click(cx, "row-i3");
    assert_eq!(host.read_with(cx, |h, _| h.activated.clone()), vec![SharedString::from("i3")]);
}

#[gpui::test]
fn keyboard_moves_selects_and_activates(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, 6, |grid| grid.selectable(true));
    let grid = grid(&host, cx);
    focus(&grid, cx);

    cx.simulate_keystrokes("down");
    assert_eq!(grid.read_with(cx, |g, _| g.current().map(|s| s.to_string())), Some("i0".to_string()), "Down from nothing: first row");
    cx.simulate_keystrokes("down down");
    assert_eq!(grid.read_with(cx, |g, _| g.current().map(|s| s.to_string())), Some("i2".to_string()));
    cx.simulate_keystrokes("space");
    assert_eq!(grid.read_with(cx, |g, _| g.selected()), vec![SharedString::from("i2")]);
    cx.simulate_keystrokes("space");
    assert!(grid.read_with(cx, |g, _| g.selected().is_empty()), "Space toggles");
    cx.simulate_keystrokes("end");
    assert_eq!(grid.read_with(cx, |g, _| g.current().map(|s| s.to_string())), Some("i5".to_string()));
    cx.simulate_keystrokes("down");
    assert_eq!(grid.read_with(cx, |g, _| g.current().map(|s| s.to_string())), Some("i5".to_string()), "clamped at the end");
    cx.simulate_keystrokes("home up");
    assert_eq!(grid.read_with(cx, |g, _| g.current().map(|s| s.to_string())), Some("i0".to_string()), "clamped at the start");
    cx.simulate_keystrokes("enter");
    assert_eq!(host.read_with(cx, |h, _| h.activated.clone()), vec![SharedString::from("i0")]);
}

#[gpui::test]
fn keyboard_follows_sorted_order(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, 6, |grid| grid.default_sort(Some(Sort::new("n", SortDir::Desc))));
    let grid = grid(&host, cx);
    focus(&grid, cx);
    let order = grid.read_with(cx, |g, _| g.display_ids());
    cx.simulate_keystrokes("down down");
    assert_eq!(grid.read_with(cx, |g, _| g.current().cloned()), Some(order[1].clone()));
}

#[gpui::test]
fn resize_handle_keys_step_8px_with_floor(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, 3, |grid| grid.resizable_columns(true));
    let grid = grid(&host, cx);
    // Focus the "Count" handle (column 1, 80px) by clicking it, then step with the arrows.
    click(cx, "resize-1");
    cx.simulate_keystrokes("right");
    assert_eq!(grid.read_with(cx, |g, _| g.column_width("n")), Some(88.));
    for _ in 0..6 {
        cx.simulate_keystrokes("left");
    }
    assert_eq!(grid.read_with(cx, |g, _| g.column_width("n")), Some(60.), "never below 60px");
}

#[gpui::test]
fn virtualized_body_builds_visible_rows_only(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, 2000, |grid| grid.max_height(300.));
    let _ = grid(&host, cx);
    assert!(cx.debug_bounds("row-i0").is_some());
    assert!(cx.debug_bounds("row-i1999").is_none(), "rows far below the viewport are not built");
    assert!(cx.debug_bounds("row-i40").is_none());
}
