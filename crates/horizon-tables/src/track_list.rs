//! `TrackList` (web `data/TrackList.tsx`; GPUIX `data/TrackList.tsx`): a selectable list whose hover/focus highlight
//! is one sunken well gliding between rows.
//!
//! Web: a `listbox`, `relative flex flex-col`; the highlight `rounded-hz-key bg-hz-key-down shadow-hz-key-down`
//! glides (`useGlide`, dur-2 ease-out) to the hovered or focused row and hides when the pointer leaves; rows
//! `relative flex items-center gap-2.5 rounded-hz-key px-2.5 text-hz-md text-hz-fg`, `h-hz-list-row` (dense
//! `h-hz-row`), selected `bg-hz-selected`, disabled 45%. Default icon: a 16px folder in `fg-subtle`; a custom icon
//! inherits the row colour. Label truncates; the description fills (`text-hz-sm fg-subtle`, truncating); trailing
//! `text-hz-xs fg-subtle`.
//!
//! Behaviour: the list is one tab stop (GPUI focus handle) with a roving current row: Up/Down/Home/End move it
//! (skipping disabled rows, clamped at the ends), Space selects it, Enter selects and activates. Click selects,
//! double click activates. The keyboard-focused row shows the 2px focus ring.
//!
//! Value flow (the `TextField` pattern): the entity holds the selected id, [`TrackList::default_value`] seeds it,
//! [`TrackList::set_value`] sets it from the owner without an echo, and every user change is reported once through
//! [`TrackList::on_change`] and [`TrackListEvent::Change`].

use horizon_core::sp;
use crate::util::{Glide, roving};
use gpui::{
    App, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, ParentElement,
    Render, SharedString, Styled, Window, div, prelude::*, px,
};
use horizon_core::interaction;
use horizon_core::motion;
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;
use std::rc::Rc;

/// One row (web `TrackItem`).
#[derive(Clone, Debug)]
pub struct TrackItem {
    pub id: SharedString,
    pub label: SharedString,
    /// Default: a folder glyph in `fg-subtle`.
    pub icon: Option<IconName>,
    pub description: Option<SharedString>,
    pub trailing: Option<SharedString>,
    pub disabled: bool,
}

impl TrackItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        TrackItem { id: id.into(), label: label.into(), icon: None, description: None, trailing: None, disabled: false }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn trailing(mut self, trailing: impl Into<SharedString>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a [`TrackList`] reports to `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackListEvent {
    /// The user selected a row (click, Space, Enter).
    Change(SharedString),
    /// Enter or double click.
    Activate(SharedString),
}

type Listener = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

pub struct TrackList {
    id: ElementId,
    items: Vec<TrackItem>,
    value: Option<SharedString>,
    dense: bool,
    /// The roving row (keyboard position), an index into `items`.
    current: Option<usize>,
    glide: Glide,
    focus: FocusHandle,
    on_change: Option<Listener>,
    on_activate: Option<Listener>,
}

impl EventEmitter<TrackListEvent> for TrackList {}

impl TrackList {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = TrackItem>, cx: &mut Context<Self>) -> Self {
        TrackList {
            id: id.into(),
            items: items.into_iter().collect(),
            value: None,
            dense: false,
            current: None,
            glide: Glide::default(),
            focus: cx.focus_handle().tab_stop(true),
            on_change: None,
            on_activate: None,
        }
    }

    /// The initially selected id (uncontrolled start).
    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    /// Rows `h-hz-row` instead of `h-hz-list-row`.
    pub fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn on_activate(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> Option<&SharedString> {
        self.value.as_ref()
    }

    /// Controlled update from the owner: emits nothing.
    pub fn set_value(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if self.value != id {
            self.value = id;
            cx.notify();
        }
    }

    pub fn set_items(&mut self, items: impl IntoIterator<Item = TrackItem>, cx: &mut Context<Self>) {
        self.items = items.into_iter().collect();
        self.current = None;
        self.glide.set(None, None);
        cx.notify();
    }

    /// Row height for the current density.
    pub fn row_height(&self, cx: &App) -> f32 {
        let space = &cx.theme().space;
        if self.dense { space.row } else { space.list_row }
    }

    /// Total height of the list (definite size for `.cached(..)` embedding).
    pub fn height(&self, cx: &App) -> f32 {
        self.row_height(cx) * self.items.len() as f32
    }

    fn glide_to(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        let height = self.row_height(cx);
        let duration = (!motion::reduced(cx)).then(|| cx.theme().duration.d2);
        if self.glide.set(row.map(|row| (row, row as f32 * height)), duration) {
            cx.notify();
        }
    }

    /// The row the keyboard starts from: the current row, else the selection, else the first enabled row.
    fn roving_row(&self) -> Option<usize> {
        let enabled = |i: &usize| !self.items[*i].disabled;
        self.current
            .filter(enabled)
            .or_else(|| self.value.as_ref().and_then(|value| self.items.iter().position(|item| item.id == *value)).filter(enabled))
            .or_else(|| (0..self.items.len()).find(enabled))
    }

    fn select(&mut self, row: usize, activate: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(row).filter(|item| !item.disabled) else { return };
        let id = item.id.clone();
        self.current = Some(row);
        if self.value.as_ref() != Some(&id) {
            self.value = Some(id.clone());
            cx.emit(TrackListEvent::Change(id.clone()));
            if let Some(listener) = self.on_change.clone() {
                listener(&id, window, cx);
            }
        }
        if activate {
            cx.emit(TrackListEvent::Activate(id.clone()));
            if let Some(listener) = self.on_activate.clone() {
                listener(&id, window, cx);
            }
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return;
        }
        let key = event.keystroke.key.as_str();
        let from = self.roving_row();
        if let Some(to) = roving(key, from, self.items.len(), |i| self.items[i].disabled) {
            cx.stop_propagation();
            self.current = Some(to);
            self.glide_to(Some(to), cx);
            cx.notify();
            return;
        }
        if matches!(key, "enter" | "space") && let Some(row) = from {
            cx.stop_propagation();
            self.select(row, key == "enter", window, cx);
        }
    }

    fn click(&mut self, row: usize, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.items[row].disabled {
            return;
        }
        window.focus(&self.focus, cx);
        self.select(row, event.click_count() >= 2, window, cx);
    }
}

impl Focusable for TrackList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TrackList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (top, moving) = self.glide.top();
        if moving {
            window.request_animation_frame();
        } else {
            self.glide.settle();
        }
        let height = self.row_height(cx);
        let ring = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let ring_row = ring.then(|| self.roving_row()).flatten();
        let theme = cx.theme();
        let c = &theme.color;
        let (md, sm, xs) = (theme.text.md, theme.text.sm, theme.text.xs);
        let radius = theme.radius.key;
        let highlight = top.map(|top| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .h(px(height))
                .child(surface(theme.depth.highlight.clone(), radius).height(height).w_full())
        });

        let label_widths: Vec<f32> = {
            let mut style = window.text_style();
            style.font_family = theme.font.sans.clone();
            self.items
                .iter()
                .map(|item| {
                    let run = style.to_run(item.label.len());
                    f32::from(window.text_system().shape_line(item.label.clone(), px(md.size), &[run], None).width)
                })
                .collect()
        };
        let rows = self.items.iter().enumerate().map(|(i, item)| {
            let selected = self.value.as_ref() == Some(&item.id);
            let icon = match item.icon {
                Some(icon) => Icon::new(icon).size(sp(16.)).color(c.fg),
                None => Icon::new(IconName::Folder).size(sp(16.)).color(c.fg_subtle),
            };
            let selector = item.id.clone();
            div()
                .id(item.id.clone())
                .debug_selector(|| format!("track-{selector}"))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(sp(10.))
                .h(px(height))
                .px(sp(10.))
                .rounded(px(radius))
                .text_color(c.fg)
                .text_size(px(md.size))
                .line_height(px(md.line_height))
                .when(selected, |this| this.bg(c.selected))
                .when(item.disabled, |this| this.opacity(0.45).cursor_not_allowed())
                .when(!item.disabled, |this| {
                    this.on_hover(cx.listener(move |list, hovered: &bool, _, cx| {
                        if *hovered {
                            list.glide_to(Some(i), cx);
                        }
                    }))
                    .on_click(cx.listener(move |list, event: &ClickEvent, window, cx| list.click(i, event, window, cx)))
                })
                .child(icon)
                // The label's flex basis is its exact (fractional) advance: GPUI ceils text widths, which would leave
                // the description a fraction of a px short and truncate it where the web fits.
                .child(div().flex_basis(px(label_widths[i])).min_w_0().truncate().child(web_text(item.label.clone())))
                .map(|this| match &item.description {
                    Some(description) => this.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(sm.size))
                            .line_height(px(sm.line_height))
                            .text_color(c.fg_subtle)
                            .child(web_text(description.clone())),
                    ),
                    None => this.child(div().flex_1()),
                })
                .children(item.trailing.clone().map(|trailing| {
                    div()
                        .flex_none()
                        .text_size(px(xs.size))
                        .line_height(px(xs.line_height))
                        .text_color(c.fg_subtle)
                        .child(web_text(trailing))
                }))
                .when(ring_row == Some(i), |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
        });

        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .font_family(theme.font.sans.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_hover(cx.listener(|list, hovered: &bool, _, cx| {
                if !*hovered {
                    list.glide_to(None, cx);
                }
            }))
            .children(highlight)
            .children(rows)
    }
}
