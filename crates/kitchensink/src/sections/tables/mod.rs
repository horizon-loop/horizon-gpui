//! Gallery sections for `horizon-tables` (cargo feature `tables`). Owned by the tables slice; see `crate::registry`.
//!
//! - `tables`: every component in its realistic states. Animations (loading skeletons, the active timeline node,
//!   syncing resource dots) run only behind "Play animations", so the page idles at 0 frames.
//! - `big-grid`: a 2,000-row DataGrid (virtualized body, selectable, sortable, resizable) filling the page.
//! - `big-tree`: a 1,000-node Tree, every folder open, virtualized.

#[path = "../../stories/tables/data.rs"]
mod data;

use crate::registry::{Page, Section};
use data::*;
use gpui::{App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};
use horizon_core::prelude::*;
use horizon_tables::prelude::*;

pub const SECTIONS: &[Section] = &[
    Section { id: "tables", title: "Tables", build: tables },
    Section { id: "big-grid", title: "Big grid (2,000 rows)", build: big_grid },
    Section { id: "big-tree", title: "Big tree (1,000 nodes)", build: big_tree },
];

/// Side-by-side demos.
fn pair() -> Div {
    div().flex().items_start().gap(px(24.))
}

/// The page's animation switch: drives the loading grid's skeletons and the resource dots directly; rows that render
/// stateless components (Timeline) read `playing`.
struct Motion {
    playing: bool,
    loading: Entity<DataGrid<Run>>,
    resources: Entity<DataGrid<ResourceRow>>,
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        Button::new("tables-motion", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                let playing = this.playing;
                this.loading.update(cx, |grid, cx| grid.set_skeleton_animated(playing, cx));
                this.resources.update(cx, |grid, cx| grid.set_columns(ResourceTable::columns(playing), cx));
                cx.notify();
            }))
    }
}

fn tables(page: &mut Page, window: &mut Window, cx: &mut App) {
    let runs_grid = cx.new(|cx| {
        DataGrid::new("gallery-runs", run_columns(), runs(), cx)
            .selectable(true)
            .resizable_columns(true)
            .default_sort(Some(Sort::new("ms", SortDir::Desc)))
            .default_selected(["r2", "r5"])
    });
    let compact = cx.new(|cx| {
        DataGrid::new("gallery-compact", run_columns(), runs().into_iter().take(4), cx).density(GridDensity::Compact)
    });
    let loading = cx.new(|cx| {
        DataGrid::new("gallery-loading", run_columns(), runs(), cx)
            .selectable(true)
            .loading(true)
            .skeleton_animated(false)
            .density(GridDensity::Compact)
    });
    let empty = cx.new(|cx| DataGrid::new("gallery-empty", run_columns(), Vec::new(), cx));
    let filtered = cx.new(|cx| {
        FilteredTable::new("gallery-filtered", run_columns(), runs(), [FilterChip::new("f1", "status", "is", "failing")], window, cx)
    });
    let resources = cx.new(|cx| ResourceTable::new("gallery-resources", resources()).animated(false).build(cx));
    let motion = cx.new(|_| Motion { playing: false, loading: loading.clone(), resources: resources.clone() });
    let properties = cx.new(|cx| PropertyGrid::new("gallery-service", service(), window, cx).collapsible_groups(true));
    let flat = cx.new(|cx| {
        PropertyGrid::new(
            "gallery-commit",
            [
                PropertyRow::new("Branch", "main").mono(true),
                PropertyRow::new("Commit", "9f3c2a1").mono(true).editable(true),
                PropertyRow::new("Author", "Ada Lovelace"),
                PropertyRow::new("Reviewer", "Apollo"),
            ],
            window,
            cx,
        )
    });
    let projects_list = cx.new(|cx| TrackList::new("gallery-projects", projects(), cx).default_value("kotlin-service"));
    let dense = cx.new(|cx| {
        TrackList::new(
            "gallery-file-menu",
            [
                TrackItem::new("open", "Open project").trailing("⌘O"),
                TrackItem::new("recent", "Recent").description("6 items"),
                TrackItem::new("clone", "Clone repository").trailing("⌘⇧C"),
                TrackItem::new("disabled", "Close project").disabled(true),
            ],
            cx,
        )
        .dense(true)
        .default_value("recent")
    });
    let (nodes, expanded) = project_tree();
    let project = cx.new(|cx| Tree::new("gallery-project", nodes, cx).default_expanded(expanded).default_selected(PROJECT_SELECTED));
    let vcs = cx.new(|cx| {
        Tree::new("gallery-vcs", vcs_tree(), cx).default_expanded(["app", "app/src"]).default_selected("app/src/RateTable.kt")
    });

    page.note(
        "Rows own their hover; grid bodies are virtualized. Tab into a grid or list and use the arrows, Space and Enter; \
         drag a header edge to resize. Animations run only while playing.",
    );
    {
        let motion = motion.clone();
        page.row(move |_, _| div().flex().child(motion.clone()));
    }

    page.heading("DataGrid", Some("Sortable headers, row selection, resizable columns, loading and empty states."));
    page.demo("Sorted by duration, two rows selected", move |_, _| runs_grid.clone());
    page.demo("Compact", move |_, _| compact.clone());
    page.demo("Loading", move |_, _| loading.clone());
    page.demo("Empty", move |_, _| empty.clone());

    page.heading("FilteredTable", Some("Chips narrow rows by substring; + Filter adds one."));
    page.demo("One chip", move |_, _| filtered.clone());

    page.heading("ResourceTable", Some("Compact listing; syncing rows pulse their dot."));
    page.demo("Resources", move |_, _| resources.clone());

    page.heading("ChangeTable", Some("Field, before, after."));
    page.demo("All fields", |_, _| ChangeTable::new(config_changes()));

    page.heading("PropertyGrid", Some("Collapsible groups and inline-editable values."));
    page.row(move |_, _| {
        pair()
            .child(div().w(px(320.)).child(properties.clone()))
            .child(div().w(px(320.)).child(flat.clone()))
    });

    page.heading("Timeline", Some("Status nodes on a rail; the active node pulses."));
    {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let playing = motion.read(cx).playing;
            pair()
                .child(div().w(px(320.)).child(Timeline::new("gallery-deploy", deploy()).animated(playing)))
                .child(div().w(px(320.)).child(Timeline::new("gallery-agent", agent_run())))
        });
    }

    page.heading("TrackList", Some("One raised highlight glides between rows."));
    page.row(move |_, _| {
        pair()
            .child(div().w(px(320.)).child(projects_list.clone()))
            .child(div().w(px(240.)).child(dense.clone()))
    });

    page.heading("Tree", Some("Roving keys, typeahead, VCS colours, indent guides."));
    page.row(move |_, _| {
        pair().child(div().w(px(300.)).child(project.clone())).child(div().w(px(300.)).child(vcs.clone()))
    });
}

fn big_grid(page: &mut Page, _: &mut Window, cx: &mut App) {
    let grid = cx.new(|cx| {
        DataGrid::new("big-grid", run_columns(), many_runs(2000), cx)
            .selectable(true)
            .resizable_columns(true)
            .max_height(640.)
            .default_sort(Some(Sort::new("ms", SortDir::Desc)))
    });
    page.note("2,000 rows; only the rows in view are built. Scroll inside the grid, hover rows, sort, select.");
    page.row(move |_, _| grid.clone());
}

fn big_tree(page: &mut Page, _: &mut Window, cx: &mut App) {
    let (nodes, expanded) = data::big_tree(1000);
    let tree = cx.new(|cx| Tree::new("big-tree", nodes, cx).default_expanded(expanded).height(640.));
    page.note("1,000 nodes, every folder open; only the rows in view are built.");
    page.row(move |_, _| div().w(px(640.)).child(tree.clone()));
}
