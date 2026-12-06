//! `PropertyGrid` (web `data/PropertyGrid.tsx`; GPUIX `data/PropertyGrid.tsx`): a two-column key/value list with
//! optional collapsible groups and inline-editable values.
//!
//! Web: rows `flex h-hz-row items-center gap-3 px-2 text-hz-base hz-hairline-b`; the key `w-2/5 shrink-0 truncate
//! fg-muted`, the value `min-w-0 flex-1 truncate fg` (mono: `font-hz-mono hz-tabular`). Editable string values are an
//! `InlineEdit` (`-ml-1.5 text-hz-base`). Groups: rows sharing `group` gather under a header in first-seen order;
//! plain groups get a mono-caps `h-hz-row px-2 text-hz-xs fg-subtle hz-hairline-b` header, collapsible ones a caps
//! `Collapsible` (horizon-navigation) whose open set is controlled here: `None` means every group is open (groups that
//! appear later start open too).
//!
//! The grid is an entity: it owns the InlineEdit entities (created once, keyed by the row key) and the open groups.

use horizon_core::sp;
use crate::util::{hairline_bottom, tabular};
use gpui::{
    AnyElement, App, AppContext, Context, ElementId, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div, prelude::*, px, relative,
};
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;
use horizon_fields::prelude::*;
use horizon_navigation::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// One key/value row (web `PropertyRow`).
#[derive(Clone, Debug, Default)]
pub struct PropertyRow {
    pub key: SharedString,
    pub value: SharedString,
    pub mono: bool,
    pub editable: bool,
    pub group: Option<SharedString>,
}

impl PropertyRow {
    pub fn new(key: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        PropertyRow { key: key.into(), value: value.into(), ..Default::default() }
    }

    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

type ValueListener = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type GroupsListener = Rc<dyn Fn(&Vec<SharedString>, &mut Window, &mut App)>;

pub struct PropertyGrid {
    id: ElementId,
    rows: Vec<PropertyRow>,
    edits: HashMap<SharedString, Entity<InlineEdit>>,
    collapsible: bool,
    /// Open groups; `None` = all.
    open: Option<Vec<SharedString>>,
    on_value_change: Option<ValueListener>,
    on_open_groups_change: Option<GroupsListener>,
}

impl PropertyGrid {
    pub fn new(
        id: impl Into<ElementId>,
        rows: impl IntoIterator<Item = PropertyRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = id.into();
        let rows: Vec<PropertyRow> = rows.into_iter().collect();
        let mut edits = HashMap::new();
        for row in rows.iter().filter(|row| row.editable) {
            let edit_id = ElementId::NamedChild(Arc::new(id.clone()), row.key.clone());
            let key = row.key.clone();
            let this = cx.entity().downgrade();
            let (value, mono) = (row.value.clone(), row.mono);
            let edit = cx.new(|cx| {
                InlineEdit::new(edit_id, window, cx).default_value(value).size(TextSize::Base).mono(mono).on_change(
                    move |value, window, cx| {
                        let key = key.clone();
                        let _ = this.update(cx, |grid, cx| grid.commit(&key, value, window, cx));
                    },
                )
            });
            edits.insert(row.key.clone(), edit);
        }
        PropertyGrid { id, rows, edits, collapsible: false, open: None, on_value_change: None, on_open_groups_change: None }
    }

    /// Group headers toggle their rows.
    pub fn collapsible_groups(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// The open groups at start (default: every group).
    pub fn default_open_groups<S: Into<SharedString>>(mut self, names: impl IntoIterator<Item = S>) -> Self {
        self.open = Some(names.into_iter().map(Into::into).collect());
        self
    }

    /// An editable value was committed: `(key, value)`.
    pub fn on_value_change(mut self, listener: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(listener));
        self
    }

    pub fn on_open_groups_change(mut self, listener: impl Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_groups_change = Some(Rc::new(listener));
        self
    }

    /// Controlled update: emits nothing. `None` opens every group.
    pub fn set_open_groups(&mut self, names: Option<Vec<SharedString>>, cx: &mut Context<Self>) {
        self.open = names;
        cx.notify();
    }

    pub fn value(&self, key: &str) -> Option<SharedString> {
        self.rows.iter().find(|row| row.key.as_ref() == key).map(|row| row.value.clone())
    }

    pub fn is_open(&self, group: &str) -> bool {
        self.open.as_ref().is_none_or(|open| open.iter().any(|name| name.as_ref() == group))
    }

    pub fn edit(&self, key: &str) -> Option<&Entity<InlineEdit>> {
        self.edits.get(key)
    }

    fn groups(&self) -> Vec<(Option<SharedString>, Vec<usize>)> {
        let mut groups: Vec<(Option<SharedString>, Vec<usize>)> = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            match groups.iter_mut().find(|(name, _)| *name == row.group) {
                Some((_, rows)) => rows.push(index),
                None => groups.push((row.group.clone(), vec![index])),
            }
        }
        groups
    }

    fn commit(&mut self, key: &SharedString, value: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.key == *key) {
            row.value = value.clone();
        }
        if let Some(listener) = self.on_value_change.clone() {
            listener(key, value, window, cx);
        }
        cx.notify();
    }

    pub fn set_group(&mut self, name: SharedString, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.open.clone().unwrap_or_else(|| self.groups().into_iter().filter_map(|(name, _)| name).collect());
        let mut next: Vec<SharedString> = base.into_iter().filter(|n| *n != name).collect();
        if open {
            next.push(name);
        }
        self.open = Some(next.clone());
        if let Some(listener) = self.on_open_groups_change.clone() {
            listener(&next, window, cx);
        }
        cx.notify();
    }

    fn render_row(&self, row: &PropertyRow, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.color;
        let value: AnyElement = match self.edits.get(&row.key) {
            // web: -ml-1.5 — cancels the inline editor's px-1.5 so its text aligns with values
            Some(edit) => div().ml(sp(-6.)).min_w_0().child(edit.clone()).into_any_element(),
            None => div().truncate().child(web_text(row.value.clone())).into_any_element(),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(12.))
            .h(px(theme.space.row))
            .px(sp(8.))
            .shadow(vec![hairline_bottom(c.line)])
            .child(
                div()
                    .w(relative(0.4))
                    .flex_none()
                    .min_w_0()
                    .truncate()
                    .text_color(c.fg_muted)
                    .child(web_text(row.key.clone())),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .text_color(c.fg)
                    .when(row.mono, |this| this.font_family(theme.font.mono.clone()).font_features(tabular()))
                    .child(value),
            )
            .into_any_element()
    }
}

impl Render for PropertyGrid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let groups = self.groups();
        let mut blocks: Vec<AnyElement> = Vec::with_capacity(groups.len());
        for (name, rows) in groups {
            let body: Vec<AnyElement> = rows.iter().map(|&i| self.render_row(&self.rows[i], cx)).collect();
            let block = match name {
                None => div().flex().flex_col().children(body).into_any_element(),
                Some(name) if !self.collapsible => {
                    let theme = cx.theme();
                    let c = &theme.color;
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .h(px(theme.space.row))
                                .px(sp(8.))
                                .shadow(vec![hairline_bottom(c.line)])
                                .child(Text::new(name).size(TextSize::Xs).caps().tracking(0.12).color(c.fg_subtle)),
                        )
                        .children(body)
                        .into_any_element()
                }
                Some(name) => {
                    let open = self.is_open(&name);
                    let group = name.clone();
                    Collapsible::new(ElementId::NamedChild(Arc::new(self.id.clone()), name.clone()))
                        .variant(CollapsibleVariant::Caps)
                        .title(name)
                        .open(open)
                        .on_open_change(cx.listener(move |grid, open: &bool, window, cx| {
                            grid.set_group(group.clone(), *open, window, cx)
                        }))
                        .children(body)
                        .into_any_element()
                }
            };
            blocks.push(block);
        }
        let theme = cx.theme();
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .text_color(theme.color.fg)
            .text_size(px(theme.text.base.size))
            .line_height(px(theme.text.base.line_height))
            .children(blocks)
    }
}
