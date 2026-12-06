//! `DataGrid` (web `data/DataGrid.tsx`; GPUIX `data/DataGrid.tsx`): sortable headers, row selection, resizable
//! columns, a fixed header, loading rows, an empty state and keyboard navigation over virtualized rows.
//!
//! Web look: `relative overflow-auto rounded-hz-card border border-hz-line bg-hz-surface text-hz-base`; header `h-8
//! bg-hz-panel/90 hz-hairline-b`, cells `px-3 hz-caps text-hz-xs text-hz-fg-subtle`; a sortable header is a button
//! (`-mx-1.5 px-1.5 py-0.5 rounded-hz-chip gap-1`, hover/active `fg`) with a 12px arrow (active: shown, turned for
//! descending; hover: 60%). Resize handle: `absolute inset-y-1 right-0 w-2 rounded-hz-chip`, a centred 1px
//! `line-strong` line, hover `bg-hz-hover`. Rows `h-hz-list-row` (compact `h-hz-row`) with `hz-hairline-b`, selected
//! `bg-hz-selected`, else `hover:bg-hz-hover`; cells `px-3`, mono columns `font-hz-mono text-hz-sm hz-tabular`. A 40px
//! select column of checkboxes (header: select all, indeterminate when some). Loading: 6 skeleton rows. Empty: one
//! `min-h-hz-list-row py-6 text-hz-sm fg-muted` row with a compact "No results" EmptyState (or a text).
//!
//! GPUI mapping:
//! - Columns are flex items (GPUI has no grid templates): a fixed width is a `flex-none` width; the rest share the free
//!   width (`flex-basis 0`, grow 1, `min-width = max(60, minWidth)`), as `minmax(min, 1fr)`.
//! - The body is a `uniform_list`: only rows in the viewport are built, so 2,000 rows cost what ~15 cost. Without
//!   `max_height` the body is as tall as its rows; with it, the body scrolls under the fixed header and wheel events
//!   stop there (the page does not scroll along).
//! - Hover is owned by the row (`.hover()` element style, the GPUIX `HoverRow` lesson): a hover change re-renders this
//!   grid's visible rows only. Embed the grid entity `.cached(..)` at a definite size so nothing else re-renders.
//! - Hairlines are inset shadows on the row (no element, no layout).
//! - Column resize captures the pointer (like `SplitPane`), so only this grid re-renders while dragging.
//!
//! Keys: the body is one tab stop with a roving current row: Up/Down/Home/End move (the row scrolls into view), Space
//! toggles its selection, Enter activates it (`on_row_activate`); a click activates too. Header buttons and resize
//! handles are tab stops (Enter/Space sort; Left/Right resize by 8px).
//!
//! Value flow (the `TextField` pattern): the entity holds sort, selection and widths; `default_*` seed them, `set_*`
//! update them from the owner without an echo, user changes are reported once through `on_*` and [`DataGridEvent`].
//!
//! Deviations: no horizontal pan when the grid is narrower than its columns' minimum widths (it clips); the header's
//! `backdrop-blur-sm` is not drawn (stock GPUI has no backdrop blur; rows never scroll under the fixed header anyway);
//! the rows' `hz-animate-fade-in` entrance is not ported.

use horizon_core::sp;
use crate::util::{hairline_bottom, roving, tabular};
use gpui::{
    AnyElement, App, ClickEvent, Context, CursorStyle, ElementId, EventEmitter, FocusHandle, Focusable, HitboxBehavior,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render,
    ScrollStrategy, ScrollWheelEvent, SharedString, Styled, UniformListScrollHandle, Window, canvas, div, prelude::*,
    px, relative, uniform_list,
};
use horizon_core::components::icon_svg;
use horizon_core::interaction;
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;
use horizon_feedback::prelude::*;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// A row of a [`DataGrid`]: anything with a stable id.
pub trait GridRow: 'static {
    fn id(&self) -> SharedString;
}

/// What a column shows for a row, and sorts by (numbers numerically, text naturally).
#[derive(Clone, Debug, PartialEq)]
pub enum CellValue {
    Text(SharedString),
    Number(f64),
}

impl CellValue {
    pub fn text(&self) -> SharedString {
        match self {
            CellValue::Text(text) => text.clone(),
            CellValue::Number(n) if n.fract() == 0. => format!("{n:.0}").into(),
            CellValue::Number(n) => n.to_string().into(),
        }
    }
}

impl From<SharedString> for CellValue {
    fn from(text: SharedString) -> Self {
        CellValue::Text(text)
    }
}

impl From<&'static str> for CellValue {
    fn from(text: &'static str) -> Self {
        CellValue::Text(text.into())
    }
}

impl From<String> for CellValue {
    fn from(text: String) -> Self {
        CellValue::Text(text.into())
    }
}

impl From<f64> for CellValue {
    fn from(n: f64) -> Self {
        CellValue::Number(n)
    }
}

impl From<u32> for CellValue {
    fn from(n: u32) -> Self {
        CellValue::Number(n as f64)
    }
}

/// Web `Column["align"]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColumnAlign {
    #[default]
    Left,
    Right,
    Center,
}

type Accessor<R> = Rc<dyn Fn(&R) -> CellValue>;
type CellRender<R> = Rc<dyn Fn(&R, &mut Window, &mut App) -> AnyElement>;

/// One column (web `Column<Row>`).
pub struct Column<R> {
    pub key: SharedString,
    pub header: SharedString,
    pub width: Option<f32>,
    pub min_width: Option<f32>,
    pub align: ColumnAlign,
    pub sortable: bool,
    pub mono: bool,
    accessor: Accessor<R>,
    render: Option<CellRender<R>>,
}

impl<R> Clone for Column<R> {
    fn clone(&self) -> Self {
        Column {
            key: self.key.clone(),
            header: self.header.clone(),
            width: self.width,
            min_width: self.min_width,
            align: self.align,
            sortable: self.sortable,
            mono: self.mono,
            accessor: self.accessor.clone(),
            render: self.render.clone(),
        }
    }
}

impl<R: 'static> Column<R> {
    /// `accessor` gives the value the column shows (as text) and sorts by.
    pub fn new<V: Into<CellValue>>(
        key: impl Into<SharedString>,
        header: impl Into<SharedString>,
        accessor: impl Fn(&R) -> V + 'static,
    ) -> Self {
        Column {
            key: key.into(),
            header: header.into(),
            width: None,
            min_width: None,
            align: ColumnAlign::Left,
            sortable: false,
            mono: false,
            accessor: Rc::new(move |row| accessor(row).into()),
            render: None,
        }
    }

    /// Fixed width in px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// Floor of a flexible column (at least 60).
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = Some(min_width);
        self
    }

    pub fn align(mut self, align: ColumnAlign) -> Self {
        self.align = align;
        self
    }

    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// `font-hz-mono text-hz-sm hz-tabular` cells.
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// Custom cell content (default: the accessor's text, truncating).
    pub fn render<E: IntoElement>(mut self, render: impl Fn(&R, &mut Window, &mut App) -> E + 'static) -> Self {
        self.render = Some(Rc::new(move |row, window, cx| render(row, window, cx).into_any_element()));
        self
    }

    pub fn value(&self, row: &R) -> CellValue {
        (self.accessor)(row)
    }

    /// Text the column shows for a row: used by sorting and by FilteredTable.
    pub fn cell_text(&self, row: &R) -> SharedString {
        self.value(row).text()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

/// Web `SortState` (`None` = unsorted).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sort {
    pub key: SharedString,
    pub dir: SortDir,
}

impl Sort {
    pub fn new(key: impl Into<SharedString>, dir: SortDir) -> Self {
        Sort { key: key.into(), dir }
    }
}

/// The sort after clicking `key`'s header: none → ascending → descending → none; another column starts ascending.
pub fn next_sort(current: Option<&Sort>, key: &SharedString) -> Option<Sort> {
    match current {
        Some(sort) if sort.key == *key && sort.dir == SortDir::Asc => Some(Sort { key: key.clone(), dir: SortDir::Desc }),
        Some(sort) if sort.key == *key => None,
        _ => Some(Sort { key: key.clone(), dir: SortDir::Asc }),
    }
}

/// Row height: comfortable = list row (36), compact = dense row (26).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridDensity {
    #[default]
    Comfortable,
    Compact,
}

/// What a [`DataGrid`] reports to `cx.subscribe`.
#[derive(Clone, Debug, PartialEq)]
pub enum DataGridEvent {
    Sort(Option<Sort>),
    /// Selected row ids in row order.
    Selection(Vec<SharedString>),
    Activate(SharedString),
    /// A column was resized to a width in px.
    Resize(SharedString, f32),
}

/// Shown when there are no rows.
#[derive(Clone, Debug)]
enum Empty {
    /// A compact EmptyState with a search icon and this title.
    State(SharedString),
    /// Plain text.
    Text(SharedString),
}

const SELECT_COL: f32 = 40.;
const HEADER_H: f32 = 32.;
const MIN_RESIZE: f32 = 60.;
const KEY_STEP: f32 = 8.;
const SKELETON_ROWS: usize = 6;
const SKELETON_W: [f32; 5] = [0.66, 0.5, 0.75, 0.33, 0.5];
/// Hover group of a sortable header button (its arrow shows at 60% on hover).
const SORT_GROUP: &str = "hz-grid-sort";

type Listener<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
struct Drag {
    column: usize,
    x: f32,
    width: f32,
}

pub struct DataGrid<R: GridRow> {
    id: ElementId,
    columns: Rc<[Column<R>]>,
    rows: Rc<[R]>,
    /// Row indexes in display (sorted) order.
    order: Vec<usize>,
    sort: Option<Sort>,
    selected: HashSet<SharedString>,
    selectable: bool,
    resizable: bool,
    density: GridDensity,
    max_height: Option<f32>,
    loading: bool,
    skeleton_animated: bool,
    empty: Empty,
    widths: HashMap<SharedString, f32>,
    /// Rendered header cell widths (select column first when selectable), from the last prepaint.
    measured: Rc<RefCell<Vec<f32>>>,
    drag: Option<Drag>,
    /// The roving row (keyboard position).
    current: Option<SharedString>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    on_sort_change: Option<Listener<Option<Sort>>>,
    on_selected_change: Option<Listener<Vec<SharedString>>>,
    on_row_activate: Option<Listener<SharedString>>,
    on_column_resize: Option<Rc<dyn Fn(&SharedString, f32, &mut Window, &mut App)>>,
}

impl<R: GridRow> EventEmitter<DataGridEvent> for DataGrid<R> {}

/// Web `localeCompare(.., { numeric: true })`, roughly: case-insensitive, digit runs compare as numbers.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let run = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = 0u128;
                    while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
                        n = n.saturating_mul(10).saturating_add(d as u128);
                        it.next();
                    }
                    n
                };
                let (x, y) = (run(&mut a), run(&mut b));
                if x != y {
                    return x.cmp(&y);
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

fn compare(a: &CellValue, b: &CellValue) -> Ordering {
    match (a, b) {
        (CellValue::Number(a), CellValue::Number(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
        _ => natural(&a.text(), &b.text()),
    }
}

impl<R: GridRow> DataGrid<R> {
    pub fn new(
        id: impl Into<ElementId>,
        columns: impl IntoIterator<Item = Column<R>>,
        rows: impl IntoIterator<Item = R>,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows: Rc<[R]> = rows.into_iter().collect();
        DataGrid {
            id: id.into(),
            columns: columns.into_iter().collect(),
            order: (0..rows.len()).collect(),
            rows,
            sort: None,
            selected: HashSet::new(),
            selectable: false,
            resizable: false,
            density: GridDensity::Comfortable,
            max_height: None,
            loading: false,
            skeleton_animated: true,
            empty: Empty::State("No results".into()),
            widths: HashMap::new(),
            measured: Rc::default(),
            drag: None,
            current: None,
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            on_sort_change: None,
            on_selected_change: None,
            on_row_activate: None,
            on_column_resize: None,
        }
    }

    pub fn default_sort(mut self, sort: Option<Sort>) -> Self {
        self.sort = sort;
        self.resort();
        self
    }

    pub fn default_selected<S: Into<SharedString>>(mut self, ids: impl IntoIterator<Item = S>) -> Self {
        self.selected = ids.into_iter().map(Into::into).collect();
        self
    }

    /// A 40px checkbox column; Space toggles the current row.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Drag or Left/Right on a header's edge handle.
    pub fn resizable_columns(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn density(mut self, density: GridDensity) -> Self {
        self.density = density;
        self
    }

    /// Caps the grid's height (border included); the body scrolls below the header.
    pub fn max_height(mut self, max_height: f32) -> Self {
        self.max_height = Some(max_height);
        self
    }

    /// Six skeleton rows instead of the data.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Whether loading skeletons shimmer (default true, as the web).
    pub fn skeleton_animated(mut self, animated: bool) -> Self {
        self.skeleton_animated = animated;
        self
    }

    /// The empty row's compact EmptyState title (default "No results").
    pub fn empty_state(mut self, title: impl Into<SharedString>) -> Self {
        self.empty = Empty::State(title.into());
        self
    }

    /// A plain text empty row instead of the EmptyState.
    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = Empty::Text(text.into());
        self
    }

    pub fn on_sort_change(mut self, listener: impl Fn(&Option<Sort>, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort_change = Some(Rc::new(listener));
        self
    }

    pub fn on_selected_change(mut self, listener: impl Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static) -> Self {
        self.on_selected_change = Some(Rc::new(listener));
        self
    }

    /// Enter on the current row, or a click on a row.
    pub fn on_row_activate(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_row_activate = Some(Rc::new(listener));
        self
    }

    pub fn on_column_resize(mut self, listener: impl Fn(&SharedString, f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_column_resize = Some(Rc::new(listener));
        self
    }

    pub fn sort(&self) -> Option<&Sort> {
        self.sort.as_ref()
    }

    /// Selected ids in row order.
    pub fn selected(&self) -> Vec<SharedString> {
        self.rows.iter().map(GridRow::id).filter(|id| self.selected.contains(id)).collect()
    }

    /// Row ids in display order.
    pub fn display_ids(&self) -> Vec<SharedString> {
        self.order.iter().map(|&i| self.rows[i].id()).collect()
    }

    pub fn current(&self) -> Option<&SharedString> {
        self.current.as_ref()
    }

    pub fn column_width(&self, key: &str) -> Option<f32> {
        self.widths.get(key).copied()
    }

    pub fn columns(&self) -> &[Column<R>] {
        &self.columns
    }

    /// New columns (a cell renderer that changed, a column added); widths set by resizing stay.
    pub fn set_columns(&mut self, columns: impl IntoIterator<Item = Column<R>>, cx: &mut Context<Self>) {
        self.columns = columns.into_iter().collect();
        self.resort();
        cx.notify();
    }

    pub fn set_rows(&mut self, rows: impl IntoIterator<Item = R>, cx: &mut Context<Self>) {
        self.rows = rows.into_iter().collect();
        self.resort();
        cx.notify();
    }

    /// Controlled update: emits nothing.
    pub fn set_sort(&mut self, sort: Option<Sort>, cx: &mut Context<Self>) {
        if self.sort != sort {
            self.sort = sort;
            self.resort();
            cx.notify();
        }
    }

    /// Controlled update: emits nothing.
    pub fn set_selected<S: Into<SharedString>>(&mut self, ids: impl IntoIterator<Item = S>, cx: &mut Context<Self>) {
        self.selected = ids.into_iter().map(Into::into).collect();
        cx.notify();
    }

    pub fn set_loading(&mut self, loading: bool, cx: &mut Context<Self>) {
        if self.loading != loading {
            self.loading = loading;
            cx.notify();
        }
    }

    pub fn set_skeleton_animated(&mut self, animated: bool, cx: &mut Context<Self>) {
        if self.skeleton_animated != animated {
            self.skeleton_animated = animated;
            cx.notify();
        }
    }

    fn row_height(&self, cx: &App) -> f32 {
        let space = &cx.theme().space;
        match self.density {
            GridDensity::Comfortable => space.list_row,
            GridDensity::Compact => space.row,
        }
    }

    fn body_height(&self, cx: &App) -> f32 {
        let content = self.order.len() as f32 * self.row_height(cx);
        match self.max_height {
            Some(max) => content.min((max - HEADER_H - 2.).max(0.)),
            None => content,
        }
    }

    /// The grid's whole height with data rows (definite size for `.cached(..)` embedding). Loading and empty grids
    /// size to their content.
    pub fn height(&self, cx: &App) -> f32 {
        HEADER_H + 2. + self.body_height(cx)
    }

    fn resort(&mut self) {
        self.order = (0..self.rows.len()).collect();
        let Some(sort) = &self.sort else { return };
        let Some(column) = self.columns.iter().find(|c| c.key == sort.key) else { return };
        let values: Vec<CellValue> = self.rows.iter().map(|row| column.value(row)).collect();
        let desc = sort.dir == SortDir::Desc;
        // `sort_by` is stable: ties keep row order in both directions (web `|| i - j`).
        self.order.sort_by(|&a, &b| {
            let order = compare(&values[a], &values[b]);
            if desc { order.reverse() } else { order }
        });
    }

    fn floor(column: &Column<R>) -> f32 {
        column.min_width.unwrap_or(MIN_RESIZE).max(MIN_RESIZE)
    }

    fn width_of(&self, column: &Column<R>) -> Option<f32> {
        self.widths.get(&column.key).copied().or(column.width)
    }

    fn min_total(&self) -> f32 {
        let select = if self.selectable { SELECT_COL } else { 0. };
        select + self.columns.iter().map(|c| self.width_of(c).unwrap_or_else(|| Self::floor(c))).sum::<f32>()
    }

    fn cell_box(&self, column: &Column<R>) -> gpui::Div {
        match self.width_of(column) {
            Some(width) => div().flex_none().w(px(width)),
            None => div().flex_basis(px(0.)).flex_grow(1.).min_w(px(Self::floor(column))),
        }
    }

    fn toggle_sort(&mut self, column: usize, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.columns[column].key.clone();
        self.sort = next_sort(self.sort.as_ref(), &key);
        self.resort();
        let sort = self.sort.clone();
        cx.emit(DataGridEvent::Sort(sort.clone()));
        if let Some(listener) = self.on_sort_change.clone() {
            listener(&sort, window, cx);
        }
        cx.notify();
    }

    fn report_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids = self.selected();
        cx.emit(DataGridEvent::Selection(ids.clone()));
        if let Some(listener) = self.on_selected_change.clone() {
            listener(&ids, window, cx);
        }
        cx.notify();
    }

    fn toggle_row(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
        self.report_selection(window, cx);
    }

    fn toggle_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = !self.rows.is_empty() && self.rows.iter().all(|row| self.selected.contains(&row.id()));
        if all {
            self.selected.clear();
        } else {
            self.selected = self.rows.iter().map(GridRow::id).collect();
        }
        self.report_selection(window, cx);
    }

    fn activate(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DataGridEvent::Activate(id.clone()));
        if let Some(listener) = self.on_row_activate.clone() {
            listener(&id, window, cx);
        }
    }

    /// Sets column `index` to `width` (clamped to `max(60, minWidth)`), reporting a change.
    fn resize(&mut self, index: usize, width: f32, window: &mut Window, cx: &mut Context<Self>) {
        let column = &self.columns[index];
        let width = width.max(MIN_RESIZE).max(column.min_width.unwrap_or(0.)).round();
        if self.widths.get(&column.key) == Some(&width) {
            return;
        }
        let key = column.key.clone();
        self.widths.insert(key.clone(), width);
        cx.emit(DataGridEvent::Resize(key.clone(), width));
        if let Some(listener) = self.on_column_resize.clone() {
            listener(&key, width, window, cx);
        }
        cx.notify();
    }

    /// The width a resize starts from: the set width, else the rendered header cell, else the declared width.
    fn current_width(&self, index: usize) -> f32 {
        let column = &self.columns[index];
        let offset = usize::from(self.selectable);
        self.widths
            .get(&column.key)
            .copied()
            .or_else(|| self.measured.borrow().get(index + offset).copied().filter(|w| *w > 0.))
            .or(column.width)
            .unwrap_or(120.)
    }

    fn current_index(&self) -> Option<usize> {
        let id = self.current.as_ref()?;
        self.order.iter().position(|&i| self.rows[i].id() == *id)
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // Keys from a focused control inside the body (a row checkbox) are not row navigation.
        if !self.focus.is_focused(window) || self.loading {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        let key = event.keystroke.key.as_str();
        let at = self.current_index();
        if let Some(to) = roving(key, at, self.order.len(), |_| false) {
            cx.stop_propagation();
            self.current = Some(self.rows[self.order[to]].id());
            self.scroll.scroll_to_item(to, ScrollStrategy::Nearest);
            cx.notify();
            return;
        }
        let Some(at) = at.or((!self.order.is_empty()).then_some(0)) else { return };
        let id = self.rows[self.order[at]].id();
        match key {
            "space" if self.selectable => {
                cx.stop_propagation();
                self.current = Some(id.clone());
                self.toggle_row(id, window, cx);
            }
            "enter" => {
                cx.stop_propagation();
                self.current = Some(id.clone());
                self.activate(id, window, cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let all = self.rows.iter().filter(|row| self.selected.contains(&row.id())).count();
        let all_state = match all {
            0 => CheckedState::Unchecked,
            n if n == self.rows.len() => CheckedState::Checked,
            _ => CheckedState::Indeterminate,
        };
        let select_disabled = self.loading || self.rows.is_empty();
        let mut cells: Vec<AnyElement> = Vec::with_capacity(self.columns.len() + 1);
        if self.selectable {
            cells.push(
                div()
                    .id("select-all-cell")
                    .debug_selector(|| "select-all".into())
                    .flex()
                    .flex_none()
                    .w(px(SELECT_COL))
                    .h_full()
                    .items_center()
                    .justify_center()
                    .child(
                        Checkbox::new(("select-all", 0usize))
                            .checked(all_state)
                            .disabled(select_disabled)
                            .gap(sp(0.))
                            .on_change(cx.listener(|grid, _: &CheckedState, window, cx| grid.toggle_all(window, cx))),
                    )
                    .into_any_element(),
            );
        }
        for (index, column) in self.columns.iter().enumerate() {
            let active = self.sort.as_ref().filter(|sort| sort.key == column.key).map(|sort| sort.dir);
            let sort_id: ElementId = ElementId::NamedChild(Arc::new(self.id.clone()), format!("sort-{}", column.key).into());
            let resize_id: ElementId =
                ElementId::NamedChild(Arc::new(self.id.clone()), format!("resize-{}", column.key).into());
            let sort_focus = column.sortable.then(|| interaction::focus(&sort_id, window, cx));
            let resize_focus = self.resizable.then(|| interaction::focus(&resize_id, window, cx));
            let theme = cx.theme();
            let c = &theme.color;
            let chip = theme.radius.chip;
            let label = Text::new(column.header.clone()).size(TextSize::Xs).caps().tracking(0.12);
            let justify = |this: gpui::Div| match column.align {
                ColumnAlign::Left => this.justify_start(),
                ColumnAlign::Right => this.justify_end(),
                ColumnAlign::Center => this.justify_center(),
            };
            let content = match sort_focus {
                Some(focus) => {
                    let arrow = icon_svg(if active == Some(SortDir::Desc) { IconName::ArrowDown } else { IconName::ArrowUp }, px(12.))
                        .text_color(c.fg)
                        .map(|this| match active {
                            Some(_) => this,
                            None => this.opacity(0.).group_hover(SORT_GROUP, |style| style.opacity(0.6)),
                        });
                    let fg = if active.is_some() { c.fg } else { c.fg_subtle };
                    let key = column.key.clone();
                    div()
                        .id(sort_id)
                        .debug_selector(|| format!("sort-{key}"))
                        .group(SORT_GROUP)
                        .relative()
                        .flex()
                        .min_w_0()
                        .items_center()
                        .gap(sp(4.))
                        .px(sp(6.))
                        .py(sp(2.))
                        .rounded(px(chip))
                        .text_color(fg)
                        .hover(|style| style.text_color(c.fg))
                        .cursor_pointer()
                        .track_focus(&focus.handle)
                        .on_click(cx.listener(move |grid, _: &ClickEvent, window, cx| grid.toggle_sort(index, window, cx)))
                        .child(label)
                        .child(arrow)
                        .when(focus.visible, |this| this.child(interaction::focus_ring(chip, c.focus_ring)))
                        .into_any_element()
                }
                None => div().min_w_0().overflow_hidden().child(label).into_any_element(),
            };
            let handle = resize_focus.map(|focus| self.resize_handle(index, resize_id, focus, cx));
            cells.push(
                justify(self.cell_box(column))
                    .relative()
                    .flex()
                    .h_full()
                    .items_center()
                    // A sortable header's button carries 6px of the cell's 12px padding (web `-mx-1.5 px-1.5`).
                    .px(sp(if column.sortable { 6. } else { 12. }))
                    .text_color(cx.theme().color.fg_subtle)
                    .child(content)
                    .children(handle)
                    .into_any_element(),
            );
        }
        let theme = cx.theme();
        let measured = self.measured.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(HEADER_H))
            .min_w(px(self.min_total()))
            .bg(theme.color.panel.opacity(0.9))
            .shadow(vec![hairline_bottom(theme.color.line)])
            .on_children_prepainted(move |bounds, _, _| {
                let mut measured = measured.borrow_mut();
                measured.clear();
                measured.extend(bounds.iter().map(|b| f32::from(b.size.width)));
            })
            .children(cells)
            .into_any_element()
    }

    /// The column edge handle: hover tint, 1px `line-strong` line, pointer-captured drag, Left/Right by 8px.
    fn resize_handle(&self, index: usize, id: ElementId, focus: interaction::Focus, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.color;
        let chip = theme.radius.chip;
        let dragging = self.drag.is_some_and(|drag| drag.column == index);
        let grid = cx.entity().downgrade();
        let press_focus = focus.handle.clone();
        let pointer = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                window.set_cursor_style(CursorStyle::ResizeColumn, &hitbox);
                let (down, moved, up) = (grid.clone(), grid.clone(), grid);
                let focus = press_focus.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                        return;
                    }
                    window.capture_pointer(hitbox.id);
                    window.focus(&focus, cx);
                    let x = f32::from(event.position.x);
                    let _ = down.update(cx, |grid, cx| {
                        grid.drag = Some(Drag { column: index, x, width: grid.current_width(index) });
                        cx.notify();
                    });
                    cx.stop_propagation();
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    let x = f32::from(event.position.x);
                    let _ = moved.update(cx, |grid, cx| {
                        if let Some(drag) = grid.drag.filter(|drag| drag.column == index) {
                            grid.resize(index, drag.width + x - drag.x, window, cx);
                        }
                    });
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    let _ = up.update(cx, |grid, cx| {
                        if grid.drag.is_some_and(|drag| drag.column == index) {
                            grid.drag = None;
                            cx.notify();
                        }
                    });
                });
            },
        )
        .absolute()
        .size_full();
        div()
            .id(id)
            .debug_selector(|| format!("resize-{index}"))
            .absolute()
            .top(px(4.))
            .bottom(px(4.))
            .right_0()
            .w(sp(8.))
            .flex()
            .justify_center()
            .rounded(px(chip))
            .when(dragging, |this| this.bg(c.hover))
            .hover(|style| style.bg(c.hover))
            .track_focus(&focus.handle)
            .on_key_down(cx.listener(move |grid, event: &KeyDownEvent, window, cx| {
                let step = match event.keystroke.key.as_str() {
                    "left" => -KEY_STEP,
                    "right" => KEY_STEP,
                    _ => return,
                };
                cx.stop_propagation();
                let width = grid.current_width(index);
                grid.resize(index, width + step, window, cx);
            }))
            .child(div().w(px(1.)).h_full().bg(c.line_strong))
            .when(focus.visible, |this| this.child(interaction::focus_ring(chip, c.focus_ring)))
            .child(pointer)
            .into_any_element()
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let row_height = self.row_height(cx);
        let ring = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let min_total = self.min_total();
        let columns = self.columns.clone();
        let rows = self.rows.clone();
        range
            .map(|position| {
                let row = &rows[self.order[position]];
                let id = row.id();
                let on = self.selected.contains(&id);
                let current = ring && self.current.as_ref().is_some_and(|current| *current == id);
                let mut cells: Vec<AnyElement> = Vec::with_capacity(columns.len() + 1);
                if self.selectable {
                    let toggle_id = id.clone();
                    cells.push(
                        div()
                            .flex()
                            .flex_none()
                            .w(px(SELECT_COL))
                            .h_full()
                            .items_center()
                            .justify_center()
                            .child(
                                Checkbox::new(ElementId::NamedChild(Arc::new(id.clone().into()), "select".into())).checked(on).tab_stop(false).gap(sp(0.)).on_change(cx.listener(
                                    move |grid, _: &CheckedState, window, cx| {
                                        // The row's click must not activate it (web `stopPropagation`).
                                        cx.stop_propagation();
                                        grid.current = Some(toggle_id.clone());
                                        grid.toggle_row(toggle_id.clone(), window, cx);
                                    },
                                )),
                            )
                            .into_any_element(),
                    );
                }
                for column in columns.iter() {
                    let theme = cx.theme();
                    let sm = theme.text.sm;
                    let mono = theme.font.mono.clone();
                    let cell = self
                        .cell_box(column)
                        .flex()
                        .h_full()
                        .items_center()
                        .px(sp(12.))
                        .overflow_hidden()
                        .map(|this| match column.align {
                            ColumnAlign::Left => this.justify_start(),
                            ColumnAlign::Right => this.justify_end(),
                            ColumnAlign::Center => this.justify_center(),
                        })
                        .when(column.mono || column.align == ColumnAlign::Right, |this| this.font_features(tabular()))
                        .when(column.mono, |this| {
                            this.font_family(mono).text_size(px(sm.size)).line_height(px(sm.line_height))
                        });
                    let content = match &column.render {
                        Some(render) => render(row, window, cx),
                        None => div().min_w_0().truncate().child(web_text(column.cell_text(row))).into_any_element(),
                    };
                    cells.push(cell.child(content).into_any_element());
                }
                let theme = cx.theme();
                let c = &theme.color;
                let (selected, hover, line, focus_ring) = (c.selected, c.hover, c.line, c.focus_ring);
                let activate_id = id.clone();
                let selector = id.clone();
                div()
                    .id(id)
                    .debug_selector(|| format!("row-{selector}"))
                    .relative()
                    .flex()
                    .items_center()
                    .w_full()
                    .h(px(row_height))
                    .min_w(px(min_total))
                    .shadow(vec![hairline_bottom(line)])
                    .map(|this| if on { this.bg(selected) } else { this.hover(move |style| style.bg(hover)) })
                    .on_click(cx.listener(move |grid, _: &ClickEvent, window, cx| {
                        window.focus(&grid.focus, cx);
                        grid.current = Some(activate_id.clone());
                        grid.activate(activate_id.clone(), window, cx);
                        cx.notify();
                    }))
                    .children(cells)
                    .when(current, |this| {
                        this.child(div().absolute().inset_0().border(px(2.)).border_color(focus_ring))
                    })
                    .into_any_element()
            })
            .collect()
    }

    fn render_skeletons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let row_height = self.row_height(cx);
        let line = cx.theme().color.line;
        (0..SKELETON_ROWS)
            .map(|i| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(row_height))
                    .min_w(px(self.min_total()))
                    .shadow(vec![hairline_bottom(line)])
                    .when(self.selectable, |this| this.child(div().flex_none().w(px(SELECT_COL))))
                    .children(self.columns.iter().enumerate().map(|(j, column)| {
                        self.cell_box(column)
                            .flex()
                            .h_full()
                            .items_center()
                            .px(sp(12.))
                            .map(|this| match column.align {
                                ColumnAlign::Left => this.justify_start(),
                                ColumnAlign::Right => this.justify_end(),
                                ColumnAlign::Center => this.justify_center(),
                            })
                            .child(
                                Skeleton::new(ElementId::NamedChild(Arc::new(self.id.clone()), format!("skeleton-{i}-{j}").into()))
                                    .height(10.)
                                    .width(relative(SKELETON_W[(i + j) % SKELETON_W.len()]))
                                    .animated(self.skeleton_animated),
                            )
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (sm, list_row, muted) = (theme.text.sm, theme.space.list_row, theme.color.fg_muted);
        let content = match &self.empty {
            Empty::State(title) => {
                EmptyState::new().size(EmptyStateSize::Sm).icon(IconName::Search).title(title.clone()).into_any_element()
            }
            Empty::Text(text) => div().child(web_text(text.clone())).into_any_element(),
        };
        div()
            .flex()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(list_row))
                    .items_center()
                    .justify_center()
                    .px(sp(12.))
                    .py(sp(24.))
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .text_color(muted)
                    .child(content),
            )
            .into_any_element()
    }
}

impl<R: GridRow> Focusable for DataGrid<R> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<R: GridRow> Render for DataGrid<R> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.render_header(window, cx);
        let body: AnyElement = if self.loading {
            div().flex().flex_col().children(self.render_skeletons(cx)).into_any_element()
        } else if self.order.is_empty() {
            self.render_empty(cx)
        } else {
            let height = self.body_height(cx);
            let scrolls = height + 0.5 < self.order.len() as f32 * self.row_height(cx);
            div()
                .id("body")
                .flex_none()
                .h(px(height))
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::on_key))
                .when(scrolls, |this| this.on_scroll_wheel(|_: &ScrollWheelEvent, _, cx| cx.stop_propagation()))
                .child(
                    uniform_list("rows", self.order.len(), cx.processor(Self::render_rows))
                        .track_scroll(&self.scroll)
                        .size_full(),
                )
                .into_any_element()
        };
        let theme = cx.theme();
        let c = &theme.color;
        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(theme.radius.card))
            .border_1()
            .border_color(c.line)
            .bg(c.surface)
            .text_color(c.fg)
            .text_size(px(theme.text.base.size))
            .line_height(px(theme.text.base.line_height))
            .child(header)
            .child(body)
    }
}
