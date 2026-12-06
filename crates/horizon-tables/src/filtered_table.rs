//! `FilteredTable` (web `data/FilteredTable.tsx`; GPUIX `data/FilteredTable.tsx`): a [`DataGrid`] under a filter bar.
//! Chips narrow rows by a case-insensitive substring on their column's text; "+ Filter" opens a menu of columns that
//! adds an empty chip and focuses its value.
//!
//! Web: `flex min-w-0 flex-col gap-2`; the bar `flex flex-wrap items-center gap-1.5`; a chip `inline-flex h-6
//! items-center gap-1.5 rounded-full bg-hz-hover-2 pl-2.5 pr-1 text-hz-sm` with the field label (`fg-muted`), the op
//! (`fg-subtle`), the value input (`font-medium fg`, `max(len, 5)ch` wide, placeholder "value") and a 16px round
//! remove button (`fg-subtle`, hover `bg-hz-hover-2 fg`); `focus-within:shadow-hz-focus`. The "Filter" trigger is a
//! secondary small Button with a plus; the menu is a DropdownMenu (here the core menu on the overlay host) with a
//! "Filter by" label and one row per column. The grid shows "No rows match these filters" when nothing matches.
//!
//! The chip values are gpui-base `InputState`s (the TextField editing engine). Typing re-filters and hands the grid
//! its new rows (`DataGrid::set_rows`), which keeps sort and selection.

use horizon_core::sp;
use crate::data_grid::{Column, DataGrid, GridRow};
use gpui::{
    App, AppContext, ClickEvent, Context, ElementId, Entity, Focusable, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window, div, prelude::*, px,
};
use gpui_base::input::{Input, InputEditorStyle, InputEvent, InputState};
use horizon_core::infra::anchor::Anchor;
use horizon_core::infra::overlay;
use horizon_core::interaction;
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;
use std::rc::Rc;
use std::sync::Arc;

/// One filter (web `FilterChip`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterChip {
    pub id: SharedString,
    /// A column key.
    pub field: SharedString,
    pub op: SharedString,
    pub value: SharedString,
}

impl FilterChip {
    pub fn new(
        id: impl Into<SharedString>,
        field: impl Into<SharedString>,
        op: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        FilterChip { id: id.into(), field: field.into(), op: op.into(), value: value.into() }
    }
}

struct Chip {
    chip: FilterChip,
    input: Entity<InputState>,
    _subscription: Subscription,
}

type Listener<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

pub struct FilteredTable<R: GridRow + Clone> {
    id: ElementId,
    columns: Rc<[Column<R>]>,
    rows: Rc<[R]>,
    chips: Vec<Chip>,
    grid: Entity<DataGrid<R>>,
    anchor: Anchor,
    menu: Option<OverlayId>,
    open_on_start: bool,
    next: usize,
    styled_for: Option<(ThemeName, bool)>,
    on_filters_change: Option<Listener<Vec<FilterChip>>>,
}

impl<R: GridRow + Clone> FilteredTable<R> {
    pub fn new(
        id: impl Into<ElementId>,
        columns: impl IntoIterator<Item = Column<R>>,
        rows: impl IntoIterator<Item = R>,
        filters: impl IntoIterator<Item = FilterChip>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = id.into();
        let columns: Rc<[Column<R>]> = columns.into_iter().collect();
        let rows: Rc<[R]> = rows.into_iter().collect();
        let grid_id = ElementId::NamedChild(Arc::new(id.clone()), "grid".into());
        let grid = {
            let columns = columns.iter().cloned().collect::<Vec<_>>();
            cx.new(|cx| DataGrid::new(grid_id, columns, Vec::new(), cx).empty_state("No rows match these filters"))
        };
        let mut table = FilteredTable {
            id,
            columns,
            rows,
            chips: Vec::new(),
            grid,
            anchor: Anchor::new(),
            menu: None,
            open_on_start: false,
            next: 1,
            styled_for: None,
            on_filters_change: None,
        };
        for chip in filters {
            table.push_chip(chip, window, cx);
        }
        table.refilter(cx);
        table
    }

    /// The "+ Filter" menu opens on the first frame (web `defaultMenuOpen`).
    pub fn default_menu_open(mut self, open: bool) -> Self {
        self.open_on_start = open;
        self
    }

    pub fn on_filters_change(mut self, listener: impl Fn(&Vec<FilterChip>, &mut Window, &mut App) + 'static) -> Self {
        self.on_filters_change = Some(Rc::new(listener));
        self
    }

    pub fn grid(&self) -> &Entity<DataGrid<R>> {
        &self.grid
    }

    pub fn filters(&self) -> Vec<FilterChip> {
        self.chips.iter().map(|chip| chip.chip.clone()).collect()
    }

    pub fn is_menu_open(&self) -> bool {
        self.menu.is_some()
    }

    /// The rows the chips let through, in source order.
    pub fn shown(&self) -> Vec<R> {
        self.rows
            .iter()
            .filter(|row| {
                self.chips.iter().all(|chip| {
                    let filter = &chip.chip;
                    let column = self.columns.iter().find(|c| c.key == filter.field);
                    match column {
                        Some(column) if !filter.value.is_empty() => {
                            column.cell_text(row).to_lowercase().contains(&filter.value.to_lowercase())
                        }
                        _ => true,
                    }
                })
            })
            .cloned()
            .collect()
    }

    fn label(&self, field: &SharedString) -> SharedString {
        self.columns.iter().find(|c| c.key == *field).map_or_else(|| field.clone(), |c| c.header.clone())
    }

    fn push_chip(&mut self, chip: FilterChip, window: &mut Window, cx: &mut Context<Self>) {
        let value = chip.value.clone();
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(value, window, cx);
            input.set_placeholder("value", window, cx);
            input
        });
        let chip_id = chip.id.clone();
        let subscription = cx.subscribe_in(&input, window, move |table, input, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let value = input.read(cx).value();
                if let Some(chip) = table.chips.iter_mut().find(|c| c.chip.id == chip_id)
                    && chip.chip.value != value
                {
                    chip.chip.value = value;
                    table.changed(window, cx);
                }
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => {}
        });
        self.chips.push(Chip { chip, input, _subscription: subscription });
        // The next render styles the new editor.
        self.styled_for = None;
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown();
        self.grid.update(cx, |grid, cx| grid.set_rows(shown, cx));
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refilter(cx);
        let filters = self.filters();
        if let Some(listener) = self.on_filters_change.clone() {
            listener(&filters, window, cx);
        }
        cx.notify();
    }

    /// Adds an empty "contains" chip for `field` and focuses its value.
    pub fn add(&mut self, field: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let id: SharedString = format!("filter-{}-{}", self.next, field).into();
        self.next += 1;
        self.push_chip(FilterChip::new(id, field, "contains", ""), window, cx);
        if let Some(chip) = self.chips.last() {
            let input = chip.input.clone();
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        self.changed(window, cx);
    }

    pub fn remove(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.chips.retain(|chip| chip.chip.id != *id);
        self.changed(window, cx);
    }

    pub fn toggle_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.take() {
            overlay::close(menu, window, cx);
            cx.notify();
            return;
        }
        let this = cx.entity().downgrade();
        let mut items = vec![MenuItem::label("filter-by", "Filter by")];
        items.extend(self.columns.iter().map(|column| {
            let (this, key) = (this.clone(), column.key.clone());
            MenuItem::action(column.key.clone(), column.header.clone()).on_select(move |window, cx| {
                let _ = this.update(cx, |table, cx| table.add(key.clone(), window, cx));
            })
        }));
        let closed = this.clone();
        let options = MenuOptions {
            keep_open_on: Some(self.anchor.clone()),
            on_close: Some(Rc::new(move |_, _, cx| {
                let _ = closed.update(cx, |table, cx| {
                    table.menu = None;
                    cx.notify();
                });
            })),
            ..MenuOptions::default()
        };
        self.menu = open_menu(self.anchor.clone(), items, options, window, cx).map(|(id, _)| id);
        cx.notify();
    }

    /// Projects the theme onto the chip editors once per theme (as TextField).
    fn sync_editors(&mut self, cx: &mut Context<Self>) {
        let theme = cx.theme();
        let key = (theme.name, theme.glass);
        if self.styled_for == Some(key) {
            return;
        }
        self.styled_for = Some(key);
        let style = InputEditorStyle {
            foreground: theme.color.fg,
            muted_foreground: theme.color.fg_subtle,
            selection: theme.color.selection_text,
            caret: theme.color.fg,
            ..InputEditorStyle::default()
        };
        for chip in &self.chips {
            chip.input.update(cx, |input, _| input.set_editor_style(style.clone()));
        }
    }
}

impl<R: GridRow + Clone> Render for FilteredTable<R> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editors(cx);
        if std::mem::take(&mut self.open_on_start) {
            let this = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let _ = this.update(cx, |table, cx| {
                    if table.menu.is_none() {
                        table.toggle_menu(window, cx);
                    }
                });
            });
        }
        let sm = cx.theme().text.sm;
        let sans = cx.theme().font.sans.clone();
        // CSS `ch`: the advance of "0" in the input's font (Inter medium, text-sm).
        let ch = {
            let mut style = window.text_style();
            style.font_family = sans;
            style.font_weight = FontWeight::MEDIUM;
            let run = style.to_run(1);
            f32::from(window.text_system().shape_line("0".into(), px(sm.size), &[run], None).width)
        };

        let mut chips = Vec::with_capacity(self.chips.len());
        for chip in &self.chips {
            let filter = &chip.chip;
            let remove_id = ElementId::NamedChild(Arc::new(filter.id.clone().into()), "remove".into());
            let focus = interaction::focus(&remove_id, window, cx);
            let focused = chip.input.read(cx).focus_handle(cx).is_focused(window);
            let label = self.label(&filter.field);
            let chars = filter.value.chars().count().max(5) as f32;
            let theme = cx.theme();
            let c = &theme.color;
            let (hover_2, fg, focus_ring) = (c.hover_2, c.fg, c.focus_ring);
            let remove = {
                let id = filter.id.clone();
                div()
                    .id(remove_id)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(sp(16.))
                    .rounded_full()
                    .text_color(c.fg_subtle)
                    .hover(move |style| style.bg(hover_2).text_color(fg))
                    .track_focus(&focus.handle)
                    .on_click(cx.listener(move |table, _: &ClickEvent, window, cx| table.remove(&id, window, cx)))
                    .child(Icon::new(IconName::Close).size(sp(12.)))
                    .when(focus.visible, |this| this.child(interaction::focus_ring(8., focus_ring)))
            };
            let theme = cx.theme();
            let c = &theme.color;
            chips.push(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(sp(6.))
                    .h(sp(24.))
                    .pl(sp(10.))
                    .pr(sp(4.))
                    .rounded_full()
                    .bg(c.hover_2)
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .when(focused, |this| {
                        this.shadow(vec![
                            gpui::BoxShadow::new(px(0.), px(0.), c.focus_ring.opacity(0.6)).spread_radius(px(1.)),
                            gpui::BoxShadow::new(px(0.), px(0.), c.focus_ring.opacity(0.16)).spread_radius(px(4.)),
                        ])
                    })
                    .child(div().flex_none().text_color(c.fg_muted).child(web_text(label)))
                    .child(div().flex_none().text_color(c.fg_subtle).child(web_text(filter.op.clone())))
                    .child(
                        div()
                            .flex_none()
                            .w(px(chars * ch))
                            .h(px(sm.line_height))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(Input::new(&chip.input)),
                    )
                    .child(remove),
            );
        }
        let this = cx.entity().downgrade();
        let trigger = Button::new(ElementId::NamedChild(Arc::new(self.id.clone()), "add-filter".into()), "Filter")
            .variant(ButtonVariant::Secondary)
            .size(Size::Sm)
            .leading(IconName::Plus)
            .on_click(move |_, window, cx| {
                let _ = this.update(cx, |table, cx| table.toggle_menu(window, cx));
            });
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .min_w_0()
            .gap(sp(8.))
            .child(div().flex().flex_wrap().items_center().gap(sp(6.)).children(chips).child(self.anchor.track(trigger)))
            .child(self.grid.clone())
    }
}
