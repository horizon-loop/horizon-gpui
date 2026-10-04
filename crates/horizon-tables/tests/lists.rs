//! TrackList, PropertyGrid and FilteredTable behaviour: TrackList roving keys and selection, PropertyGrid group
//! toggling, FilteredTable chips narrowing the grid's rows.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, ParentElement, Render, SharedString, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use horizon_core::prelude::*;
use horizon_tables::prelude::*;

fn theme(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light)));
        gpui_base::init(cx);
    });
}

struct Wrap<V: 'static>(Entity<V>);

impl<V: Render> Render for Wrap<V> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.)).h(px(500.)).child(self.0.clone())
    }
}

fn items() -> Vec<TrackItem> {
    vec![
        TrackItem::new("a", "alpha"),
        TrackItem::new("b", "beta").disabled(true),
        TrackItem::new("c", "gamma"),
        TrackItem::new("d", "delta"),
    ]
}

fn track(cx: &mut TestAppContext) -> (Entity<TrackList>, &mut VisualTestContext) {
    theme(cx);
    let (wrap, cx) = cx.add_window_view(|_, cx| Wrap(cx.new(|cx| TrackList::new("list", items(), cx).default_value("a"))));
    let list = wrap.read_with(cx, |w, _| w.0.clone());
    cx.run_until_parked();
    (list, cx)
}

#[gpui::test]
fn track_list_keys_skip_disabled_and_select(cx: &mut TestAppContext) {
    let (list, cx) = track(cx);
    cx.update(|window, cx| {
        let handle = list.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    });
    cx.simulate_keystrokes("down");
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("a".into()), "moving does not select");
    cx.simulate_keystrokes("space");
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("c".into()), "Down skipped the disabled row");
    cx.simulate_keystrokes("end enter");
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("d".into()));
}

#[gpui::test]
fn track_list_click_selects_disabled_ignored(cx: &mut TestAppContext) {
    let (list, cx) = track(cx);
    let at = cx.debug_bounds("track-c").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("c".into()));
    let at = cx.debug_bounds("track-b").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("c".into()));
}

#[gpui::test]
fn property_grid_groups_toggle(cx: &mut TestAppContext) {
    theme(cx);
    let (wrap, cx) = cx.add_window_view(|window, cx| {
        let rows = [
            PropertyRow::new("Name", "billing").group("General").editable(true),
            PropertyRow::new("Heap", "2.4 GB").group("Runtime").mono(true),
        ];
        Wrap(cx.new(|cx| PropertyGrid::new("props", rows, window, cx).collapsible_groups(true).default_open_groups(["General"])))
    });
    let grid = wrap.read_with(cx, |w, _| w.0.clone());
    cx.run_until_parked();
    assert!(grid.read_with(cx, |g, _| g.is_open("General") && !g.is_open("Runtime")));
    cx.update(|window, cx| grid.update(cx, |g, cx| g.set_group("Runtime".into(), true, window, cx)));
    assert!(grid.read_with(cx, |g, _| g.is_open("General") && g.is_open("Runtime")));
    assert!(grid.read_with(cx, |g, _| g.edit("Name").is_some() && g.edit("Heap").is_none()), "only editable rows edit");
}

#[derive(Clone)]
struct Run {
    id: SharedString,
    status: SharedString,
    owner: SharedString,
}

impl GridRow for Run {
    fn id(&self) -> SharedString {
        self.id.clone()
    }
}

#[gpui::test]
fn filtered_table_chips_narrow_rows(cx: &mut TestAppContext) {
    theme(cx);
    let runs = vec![
        Run { id: "1".into(), status: "passing".into(), owner: "Ada".into() },
        Run { id: "2".into(), status: "failing".into(), owner: "Grace".into() },
        Run { id: "3".into(), status: "failing".into(), owner: "Ada".into() },
    ];
    let (wrap, cx) = cx.add_window_view(move |window, cx| {
        let columns = vec![
            Column::new("status", "Status", |r: &Run| r.status.clone()),
            Column::new("owner", "Owner", |r: &Run| r.owner.clone()),
        ];
        Wrap(cx.new(|cx| FilteredTable::new("ft", columns, runs, [FilterChip::new("f", "status", "is", "FAIL")], window, cx)))
    });
    let table = wrap.read_with(cx, |w, _| w.0.clone());
    cx.run_until_parked();
    let shown = |cx: &mut VisualTestContext| {
        let grid = table.read_with(cx, |t, _| t.grid().clone());
        grid.read_with(cx, |g, _| g.display_ids())
    };
    assert_eq!(shown(cx), vec![SharedString::from("2"), "3".into()], "case-insensitive substring");
    cx.update(|window, cx| table.update(cx, |t, cx| t.add("owner".into(), window, cx)));
    assert_eq!(table.read_with(cx, |t, _| t.filters().len()), 2);
    assert_eq!(shown(cx).len(), 2, "an empty chip lets every row through");
    let id = table.read_with(cx, |t, _| t.filters()[0].id.clone());
    cx.update(|window, cx| table.update(cx, |t, cx| t.remove(&id, window, cx)));
    assert_eq!(shown(cx).len(), 3);
}
