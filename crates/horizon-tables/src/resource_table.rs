//! `ResourceTable` (web `data/ResourceTable.tsx`; GPUIX `data/ResourceTable.tsx`): a compact resource listing on
//! [`DataGrid`] with fixed columns (name, type, status dot, updated, size).
//!
//! Syncing rows pulse their status dot ([`horizon_data::StatusDot`], an isolated view per dot, keyed by the row id).
//! [`ResourceTable::animated`] (default true, as the web) turns the pulses off, so a page idles at 0 frames.
//! Not ported: the one-off shimmer sweep across a syncing row as it appears (`hz-animate-shimmer` once): in a
//! virtualized body it would replay whenever the row re-enters the viewport.
//!
//! ```ignore
//! let table = cx.new(|cx| ResourceTable::new("resources", rows).build(cx));   // Entity<DataGrid<ResourceRow>>
//! ```

use crate::data_grid::{Column, ColumnAlign, DataGrid, GridDensity, GridRow};
use gpui::{Context, ElementId, SharedString};
use horizon_data::prelude::*;
use std::sync::Arc;

/// Web `ResourceRow["status"]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResourceStatus {
    #[default]
    Ok,
    Warning,
    Error,
    Syncing,
}

impl ResourceStatus {
    pub fn label(self) -> &'static str {
        match self {
            ResourceStatus::Ok => "Healthy",
            ResourceStatus::Warning => "Degraded",
            ResourceStatus::Error => "Failing",
            ResourceStatus::Syncing => "Syncing",
        }
    }

    fn dot(self) -> DotStatus {
        match self {
            ResourceStatus::Ok => DotStatus::Success,
            ResourceStatus::Warning => DotStatus::Warning,
            ResourceStatus::Error => DotStatus::Error,
            ResourceStatus::Syncing => DotStatus::Syncing,
        }
    }
}

/// One resource (web `ResourceRow`).
#[derive(Clone, Debug)]
pub struct ResourceRow {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: SharedString,
    pub status: ResourceStatus,
    pub updated: SharedString,
    pub size: Option<SharedString>,
}

impl ResourceRow {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        status: ResourceStatus,
        updated: impl Into<SharedString>,
    ) -> Self {
        ResourceRow { id: id.into(), name: name.into(), kind: kind.into(), status, updated: updated.into(), size: None }
    }

    pub fn size(mut self, size: impl Into<SharedString>) -> Self {
        self.size = Some(size.into());
        self
    }
}

impl GridRow for ResourceRow {
    fn id(&self) -> SharedString {
        self.id.clone()
    }
}

pub struct ResourceTable {
    id: ElementId,
    rows: Vec<ResourceRow>,
    animated: bool,
}

impl ResourceTable {
    pub fn new(id: impl Into<ElementId>, rows: impl IntoIterator<Item = ResourceRow>) -> Self {
        ResourceTable { id: id.into(), rows: rows.into_iter().collect(), animated: true }
    }

    /// Syncing dots pulse. Default true.
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// The web columns.
    pub fn columns(animated: bool) -> Vec<Column<ResourceRow>> {
        vec![
            Column::new("name", "Name", |r: &ResourceRow| r.name.clone()).mono(true).sortable(true).min_width(160.),
            Column::new("type", "Type", |r: &ResourceRow| r.kind.clone()).width(110.),
            Column::new("status", "Status", |r: &ResourceRow| SharedString::new_static(r.status.label()))
                .width(120.)
                .render(move |r: &ResourceRow, _, _| {
                    StatusDot::new(r.status.dot()).label(r.status.label()).id(ElementId::NamedChild(Arc::new(r.id.clone().into()), "dot".into())).pulse(animated)
                }),
            Column::new("updated", "Updated", |r: &ResourceRow| r.updated.clone()).width(110.),
            Column::new("size", "Size", |r: &ResourceRow| r.size.clone().unwrap_or_else(|| "-".into()))
                .align(ColumnAlign::Right)
                .mono(true)
                .width(90.),
        ]
    }

    pub fn build(self, cx: &mut Context<DataGrid<ResourceRow>>) -> DataGrid<ResourceRow> {
        DataGrid::new(self.id, Self::columns(self.animated), self.rows, cx).density(GridDensity::Compact)
    }
}
