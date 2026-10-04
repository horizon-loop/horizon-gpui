//! Web preview stories `ChangeTable/*`, `DataGrid/*`, `FilteredTable/*`, `ResourceTable/*`.

use super::data::*;
use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, Entity, ParentElement, Styled, Window, div, px};
use horizon_core::prelude::*;
use horizon_tables::prelude::*;

/// Web `pad`: `padding: 16`.
fn pad() -> Div {
    div().flex().flex_col().p(px(16.))
}

/// Web DarkTheme wrapper: `pad` on `bg-hz-canvas`, filling the story box.
fn dark(cx: &App) -> Div {
    pad().size_full().bg(cx.theme().color.canvas)
}

// ChangeTable ---------------------------------------------------------------------------------------------------

pub const CHANGE_ALL_FIELDS: Story = Story {
    component: "ChangeTable",
    story: "AllFields",
    width: 649.,
    height: 222.,
    build: |_, _| element_fn(|_, _| pad().child(ChangeTable::new(config_changes()))),
};

pub const CHANGE_CHANGES_ONLY: Story = Story {
    component: "ChangeTable",
    story: "ChangesOnly",
    width: 649.,
    height: 196.,
    build: |_, _| element_fn(|_, _| pad().child(ChangeTable::new(config_changes()).show_unchanged(false))),
};

pub const CHANGE_RATE_TABLE_REFACTOR: Story = Story {
    component: "ChangeTable",
    story: "RateTableRefactor",
    width: 649.,
    height: 196.,
    build: |_, _| {
        element_fn(|_, _| {
            pad().child(ChangeTable::new([
                DiffRow::new("a", "rates.source", "InvoiceService", "RateTable", Change::Modified),
                DiffRow::new("b", "rates.cacheTtl", "-", "10m", Change::Added),
                DiffRow::new("c", "rates.rounding", "HALF_UP", "HALF_EVEN", Change::Modified),
                DiffRow::new("d", "rates.legacyLookup", "enabled", "-", Change::Removed),
                DiffRow::new("e", "currency.default", "EUR", "EUR", Change::Unchanged),
            ]))
        })
    },
};

pub const CHANGE_DARK_THEME: Story = Story {
    component: "ChangeTable",
    story: "DarkTheme",
    width: 649.,
    height: 222.,
    build: |_, _| element_fn(|_, cx| dark(cx).child(ChangeTable::new(config_changes()))),
};

// DataGrid ------------------------------------------------------------------------------------------------------

fn grid(build: impl FnOnce(&mut gpui::Context<DataGrid<Run>>) -> DataGrid<Run>, cx: &mut App) -> Entity<DataGrid<Run>> {
    cx.new(build)
}

pub const GRID_SORTED_WITH_SELECTION: Story = Story {
    component: "DataGrid",
    story: "SortedWithSelection",
    width: 774.,
    height: 354.,
    build: |_, cx| {
        let grid = grid(
            |cx| {
                DataGrid::new("runs", run_columns(), runs(), cx)
                    .selectable(true)
                    .resizable_columns(true)
                    .default_sort(Some(Sort::new("ms", SortDir::Desc)))
                    .default_selected(["r2", "r5"])
            },
            cx,
        );
        element_fn(move |_, _| pad().child(grid.clone()))
    },
};

pub const GRID_COMPACT: Story = Story {
    component: "DataGrid",
    story: "Compact",
    width: 734.,
    height: 196.,
    build: |_, cx| {
        let grid = grid(
            |cx| {
                DataGrid::new("runs", run_columns(), runs().into_iter().take(5), cx)
                    .density(GridDensity::Compact)
                    .default_sort(Some(Sort::new("name", SortDir::Asc)))
            },
            cx,
        );
        element_fn(move |_, _| pad().child(grid.clone()))
    },
};

pub const GRID_LOADING: Story = Story {
    component: "DataGrid",
    story: "Loading",
    width: 774.,
    height: 222.,
    build: |_, cx| {
        let grid = grid(
            |cx| {
                DataGrid::new("runs", run_columns(), runs(), cx)
                    .selectable(true)
                    .loading(true)
                    .skeleton_animated(false)
                    .density(GridDensity::Compact)
            },
            cx,
        );
        element_fn(move |_, _| pad().child(grid.clone()))
    },
};

pub const GRID_EMPTY: Story = Story {
    component: "DataGrid",
    story: "Empty",
    width: 734.,
    height: 130.,
    build: |_, cx| {
        let grid = grid(|cx| DataGrid::new("runs", run_columns(), Vec::new(), cx).empty_text("No test runs yet"), cx);
        element_fn(move |_, _| pad().child(grid.clone()))
    },
};

pub const GRID_DARK_THEME: Story = Story {
    component: "DataGrid",
    story: "DarkTheme",
    width: 774.,
    height: 282.,
    build: |_, cx| {
        let grid = grid(
            |cx| {
                DataGrid::new("runs", run_columns(), runs().into_iter().take(6), cx)
                    .selectable(true)
                    .default_sort(Some(Sort::new("ms", SortDir::Desc)))
                    .default_selected(["r2"])
            },
            cx,
        );
        element_fn(move |_, cx| dark(cx).child(grid.clone()))
    },
};

// FilteredTable -------------------------------------------------------------------------------------------------

fn filtered(filters: Vec<FilterChip>, menu_open: bool, window: &mut Window, cx: &mut App) -> Entity<FilteredTable<Run>> {
    cx.new(|cx| FilteredTable::new("runs", run_columns(), runs(), filters, window, cx).default_menu_open(menu_open))
}

pub const FILTERED_ONE_CHIP: Story = Story {
    component: "FilteredTable",
    story: "OneChip",
    width: 734.,
    height: 172.,
    build: |window, cx| {
        let table = filtered(vec![FilterChip::new("f1", "status", "is", "failing")], false, window, cx);
        element_fn(move |_, _| pad().child(table.clone()))
    },
};

pub const FILTERED_MENU_OPEN: Story = Story {
    component: "FilteredTable",
    story: "MenuOpen",
    width: 734.,
    height: 320.,
    build: |window, cx| {
        let table = filtered(vec![FilterChip::new("f1", "owner", "contains", "Grace")], true, window, cx);
        element_fn(move |_, _| pad().min_h(px(320.)).child(table.clone()))
    },
};

pub const FILTERED_NO_MATCH: Story = Story {
    component: "FilteredTable",
    story: "NoMatch",
    width: 734.,
    height: 264.,
    build: |window, cx| {
        let table = filtered(
            vec![FilterChip::new("a", "status", "is", "passing"), FilterChip::new("b", "owner", "contains", "Liskov")],
            false,
            window,
            cx,
        );
        element_fn(move |_, _| pad().child(table.clone()))
    },
};

pub const FILTERED_DARK_THEME: Story = Story {
    component: "FilteredTable",
    story: "DarkTheme",
    width: 734.,
    height: 172.,
    build: |window, cx| {
        let table = filtered(vec![FilterChip::new("f1", "status", "is", "failing")], false, window, cx);
        element_fn(move |_, cx| dark(cx).child(table.clone()))
    },
};

// ResourceTable -------------------------------------------------------------------------------------------------

fn resource_table(rows: Vec<ResourceRow>, cx: &mut App) -> Entity<DataGrid<ResourceRow>> {
    cx.new(|cx| ResourceTable::new("resources", rows).animated(false).build(cx))
}

pub const RESOURCES_RESOURCES: Story = Story {
    component: "ResourceTable",
    story: "Resources",
    width: 624.,
    height: 248.,
    build: |_, cx| {
        let table = resource_table(resources(), cx);
        element_fn(move |_, _| pad().child(table.clone()))
    },
};

pub const RESOURCES_ALL_HEALTHY: Story = Story {
    component: "ResourceTable",
    story: "AllHealthy",
    width: 624.,
    height: 144.,
    build: |_, cx| {
        use ResourceStatus::Ok;
        let table = resource_table(
            vec![
                ResourceRow::new("1", "rate-table-cache", "cache", Ok, "1 min ago").size("512 MB"),
                ResourceRow::new("2", "invoice-api", "service", Ok, "6 min ago").size("188 MB"),
                ResourceRow::new("3", "ledger-replica", "database", Ok, "9 min ago").size("4.7 GB"),
            ],
            cx,
        );
        element_fn(move |_, _| pad().child(table.clone()))
    },
};

pub const RESOURCES_EMPTY: Story = Story {
    component: "ResourceTable",
    story: "Empty",
    width: 624.,
    height: 230.,
    build: |_, cx| {
        let table = resource_table(Vec::new(), cx);
        element_fn(move |_, _| pad().child(table.clone()))
    },
};

pub const RESOURCES_DARK_THEME: Story = Story {
    component: "ResourceTable",
    story: "DarkTheme",
    width: 624.,
    height: 248.,
    build: |_, cx| {
        let table = resource_table(resources(), cx);
        element_fn(move |_, cx| dark(cx).child(table.clone()))
    },
};
