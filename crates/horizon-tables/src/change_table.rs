//! `ChangeTable` (web `data/ChangeTable.tsx`; GPUIX `data/ChangeTable.tsx`): a three-column field / before / after
//! diff with a coloured change marker on each row.
//!
//! Web: `overflow-hidden rounded-hz-card border border-hz-line bg-hz-surface`; columns
//! `minmax(0,1fr) minmax(0,1.5fr) minmax(0,1.5fr)` (flex basis 0, grow 1 / 1.5 / 1.5 here); header `h-8 bg-hz-panel
//! hz-hairline-b hz-caps text-hz-xs text-hz-fg-subtle`; rows `hz-hairline-b` with a 2px marker on the left edge,
//! cells `min-h-hz-row px-3 py-1 font-hz-mono text-hz-sm`. Removed and modified "before" values are struck through
//! on `danger-tint`, added and modified "after" values sit on `success-tint`.

use horizon_core::sp;
use crate::util::hairline_bottom;
use gpui::{App, Div, Hsla, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px};
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;

/// Web `DiffRow["change"]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Change {
    Added,
    Removed,
    #[default]
    Modified,
    Unchanged,
}

impl Change {
    pub fn name(self) -> &'static str {
        match self {
            Change::Added => "added",
            Change::Removed => "removed",
            Change::Modified => "modified",
            Change::Unchanged => "unchanged",
        }
    }
}

/// One field of the diff (web `DiffRow`).
#[derive(Clone, Debug)]
pub struct DiffRow {
    pub id: SharedString,
    pub field: SharedString,
    pub before: SharedString,
    pub after: SharedString,
    pub change: Change,
}

impl DiffRow {
    pub fn new(
        id: impl Into<SharedString>,
        field: impl Into<SharedString>,
        before: impl Into<SharedString>,
        after: impl Into<SharedString>,
        change: Change,
    ) -> Self {
        DiffRow { id: id.into(), field: field.into(), before: before.into(), after: after.into(), change }
    }
}

#[derive(IntoElement)]
pub struct ChangeTable {
    rows: Vec<DiffRow>,
    show_unchanged: bool,
    style: StyleRefinement,
}

impl ChangeTable {
    pub fn new(rows: impl IntoIterator<Item = DiffRow>) -> Self {
        ChangeTable { rows: rows.into_iter().collect(), show_unchanged: true, style: StyleRefinement::default() }
    }

    /// Default true; false hides `Change::Unchanged` rows.
    pub fn show_unchanged(mut self, show: bool) -> Self {
        self.show_unchanged = show;
        self
    }
}

impl Styled for ChangeTable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Grid track weights (web `1fr 1.5fr 1.5fr`).
const TRACKS: [f32; 3] = [1., 1.5, 1.5];

fn track(index: usize) -> Div {
    div().flex_basis(px(0.)).flex_grow(TRACKS[index]).min_w_0()
}

impl RenderOnce for ChangeTable {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.color;
        let (sm, base) = (theme.text.sm, theme.text.base);
        let mono = theme.font.mono.clone();
        let row_min = theme.space.row;

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(sp(32.))
            .bg(c.panel)
            .shadow(vec![hairline_bottom(c.line)])
            .children(["Field", "Before", "After"].into_iter().enumerate().map(|(i, label)| {
                track(i).px(sp(12.)).child(Text::new(label).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle))
            }));

        let cell = |i: usize, text: SharedString, fg: Hsla, fill: Option<Hsla>, strike: bool| {
            track(i)
                .flex()
                .items_center()
                .min_h(px(row_min))
                .px(sp(12.))
                .py(sp(4.))
                .text_color(fg)
                .when_some(fill, |this, fill| this.bg(fill))
                .when(strike, |this| this.line_through())
                .child(div().min_w_0().truncate().child(web_text(text)))
        };

        let rows = self.rows.into_iter().filter(|row| self.show_unchanged || row.change != Change::Unchanged).map(|row| {
            let marker = match row.change {
                Change::Added => Some(c.vcs_added),
                Change::Removed => Some(c.vcs_deleted),
                Change::Modified => Some(c.vcs_modified),
                Change::Unchanged => None,
            };
            let (before_fg, before_fill, strike) = match row.change {
                Change::Added => (c.fg_subtle, None, false),
                Change::Removed | Change::Modified => (c.danger_fg, Some(c.danger_tint), true),
                Change::Unchanged => (c.fg_muted, None, false),
            };
            let (after_fg, after_fill) = match row.change {
                Change::Added | Change::Modified => (c.success_fg, Some(c.success_tint)),
                Change::Removed => (c.fg_subtle, None),
                Change::Unchanged => (c.fg_muted, None),
            };
            div()
                .relative()
                .flex()
                .flex_none()
                .items_stretch()
                .shadow(vec![hairline_bottom(c.line)])
                .child(cell(0, row.field, c.fg, None, false))
                .child(cell(1, row.before, before_fg, before_fill, strike))
                .child(cell(2, row.after, after_fg, after_fill, false))
                .when_some(marker, |this, marker| this.child(div().absolute().top_0().bottom_0().left_0().w(px(2.)).bg(marker)))
        });

        let mut root = div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(theme.radius.card))
            .border_1()
            .border_color(c.line)
            .bg(c.surface)
            .text_color(c.fg)
            .text_size(px(base.size))
            .line_height(px(base.line_height));
        root.style().refine(&self.style);
        root.child(header).child(
            div()
                .flex()
                .flex_col()
                .font_family(mono)
                .text_size(px(sm.size))
                .line_height(px(sm.line_height))
                .children(rows),
        )
    }
}
