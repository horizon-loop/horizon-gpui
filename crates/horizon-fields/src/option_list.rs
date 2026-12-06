//! The floating option list of Select, Combobox and TagInput: a tray (`hz-tray rounded-hz-tray p-2`) of 36px rows
//! whose highlighted row sinks (web `OPTION`, core [`ListRow`]), opened on the core overlay host.
//!
//! The list is its own small entity so highlight changes (hover, arrows) re-render only the panel. Who owns the keys
//! differs: Select moves focus into the list (key context [`keys::LISTBOX`]); Combobox and TagInput keep focus in
//! their input and drive the highlight through [`OptionList::move_highlight`].

use horizon_core::sp;
use crate::keys::{self, Cancel, Confirm, Down, First, Last, Up};
use gpui::{
    App, Context, ElementId, FocusHandle, Focusable, FontWeight, HighlightStyle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    StyledText, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::ActiveTheme;
use horizon_core::components::{Icon, IconName, Text, TextSize};
use horizon_core::components::text::web_text;
use horizon_core::infra::anchor::Anchor;
use horizon_core::infra::list::{self, GroupLabel, ListRow, Typeahead};
use horizon_core::surface::Surface;
use std::rc::Rc;

/// One choice of a [`crate::Select`] or [`crate::Combobox`] (web `SelectOption`).
#[derive(Clone, Debug, PartialEq)]
pub struct SelectOption {
    pub value: SharedString,
    pub label: SharedString,
    pub icon: Option<IconName>,
    pub description: Option<SharedString>,
    pub disabled: bool,
    /// Options with a group are listed under a caps label, after the ungrouped ones (first-seen order).
    pub group: Option<SharedString>,
}

impl SelectOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        SelectOption { value: value.into(), label: label.into(), icon: None, description: None, disabled: false, group: None }
    }

    /// An option whose label is its value.
    pub fn plain(value: impl Into<SharedString>) -> Self {
        let value = value.into();
        Self::new(value.clone(), value)
    }

    /// A 16px `fg-subtle` icon before the label (rows only; the Select trigger shows the label).
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// `text-sm fg-subtle` after the label.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// Ungrouped options first, then the groups in first-seen order (web `Select` grouping). Returns the options in
/// display order and, per group start, the label to show before that display index.
pub(crate) fn group_options(options: &[SelectOption]) -> (Vec<SelectOption>, Vec<(usize, SharedString)>) {
    let mut groups: Vec<(Option<SharedString>, Vec<SelectOption>)> = Vec::new();
    for option in options {
        match groups.iter_mut().find(|(name, _)| *name == option.group) {
            Some((_, list)) => list.push(option.clone()),
            None => groups.push((option.group.clone(), vec![option.clone()])),
        }
    }
    groups.sort_by_key(|(name, _)| name.is_some());
    let mut flat = Vec::with_capacity(options.len());
    let mut labels = Vec::new();
    for (name, list) in groups {
        if let Some(name) = name {
            labels.push((flat.len(), name));
        }
        flat.extend(list);
    }
    (flat, labels)
}

/// How a row draws its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowStyle {
    /// Select: icon, label, description, check pushed to the end.
    Select,
    /// Combobox: like Select, with the query bolded inside the label.
    Combobox,
    /// TagInput suggestions: the label only.
    Plain,
}

type Choose = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

pub(crate) struct OptionList {
    id: ElementId,
    rows: Vec<SelectOption>,
    labels: Vec<(usize, SharedString)>,
    style: RowStyle,
    highlight: Option<usize>,
    checked: Option<SharedString>,
    query: SharedString,
    empty_text: Option<SharedString>,
    max_height: Option<f32>,
    /// The trigger / well: the tray is at least as wide (`min-w-[var(--radix-*-trigger-width)]`).
    anchor: Anchor,
    /// Select only: the list owns focus and its keys.
    focus: Option<FocusHandle>,
    typeahead: Typeahead,
    scroll: ScrollHandle,
    on_choose: Choose,
    on_dismiss: Option<Dismiss>,
}

impl OptionList {
    pub(crate) fn new(
        id: impl Into<ElementId>,
        style: RowStyle,
        anchor: Anchor,
        on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        OptionList {
            id: id.into(),
            rows: Vec::new(),
            labels: Vec::new(),
            style,
            highlight: None,
            checked: None,
            query: SharedString::default(),
            empty_text: None,
            max_height: None,
            anchor,
            focus: None,
            typeahead: Typeahead::default(),
            scroll: ScrollHandle::new(),
            on_choose: Rc::new(on_choose),
            on_dismiss: None,
        }
    }

    /// The list takes focus and handles Up/Down/Home/End/Enter/Space, typeahead and Tab itself (Select).
    pub(crate) fn focusable(mut self, cx: &mut Context<Self>, on_dismiss: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        keys::ensure(cx);
        self.focus = Some(cx.focus_handle());
        self.on_dismiss = Some(Rc::new(on_dismiss));
        self
    }

    pub(crate) fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Shown in the tray while no row matches.
    pub(crate) fn set_empty_text(&mut self, text: Option<SharedString>, cx: &mut Context<Self>) {
        if self.empty_text != text {
            self.empty_text = text;
            cx.notify();
        }
    }

    /// Replaces the rows (display order) and group labels; keeps the highlight only if it still points at a row.
    pub(crate) fn set_rows(&mut self, rows: Vec<SelectOption>, labels: Vec<(usize, SharedString)>, cx: &mut Context<Self>) {
        if self.rows != rows || self.labels != labels {
            self.rows = rows;
            self.labels = labels;
            if self.highlight.is_some_and(|index| index >= self.rows.len()) {
                self.highlight = None;
            }
            cx.notify();
        }
    }

    pub(crate) fn set_checked(&mut self, value: Option<SharedString>, cx: &mut Context<Self>) {
        if self.checked != value {
            self.checked = value;
            cx.notify();
        }
    }

    pub(crate) fn set_query(&mut self, query: SharedString, cx: &mut Context<Self>) {
        if self.query != query {
            self.query = query;
            cx.notify();
        }
    }

    pub(crate) fn highlight(&self) -> Option<usize> {
        self.highlight
    }

    pub(crate) fn set_highlight(&mut self, highlight: Option<usize>, cx: &mut Context<Self>) {
        if self.highlight != highlight {
            self.highlight = highlight;
            if let Some(index) = highlight {
                self.scroll.scroll_to_item(self.block_index(index));
            }
            cx.notify();
        }
    }

    /// Steps the highlight (±1), wrapping and skipping disabled rows. Returns false when no row is enabled.
    pub(crate) fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let rows = &self.rows;
        let next = list::move_highlight(self.highlight, delta, rows.len(), |i| rows[i].disabled);
        if next.is_none() {
            return false;
        }
        self.set_highlight(next, cx);
        true
    }

    /// Index among the scrolled element's children: group labels come before their first row.
    fn block_index(&self, row: usize) -> usize {
        row + self.labels.iter().filter(|(start, _)| *start <= row).count()
    }

    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.get(index).is_some_and(|row| !row.disabled) {
            let on_choose = self.on_choose.clone();
            // Outside this entity's update: the owner closes the overlay and may read the list.
            window.defer(cx, move |window, cx| on_choose(index, window, cx));
        }
    }

    fn on_up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.move_highlight(-1, cx);
    }

    fn on_down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.move_highlight(1, cx);
    }

    fn on_first(&mut self, _: &First, _: &mut Window, cx: &mut Context<Self>) {
        let rows = &self.rows;
        let first = list::first_enabled(rows.len(), |i| rows[i].disabled);
        self.set_highlight(first, cx);
    }

    fn on_last(&mut self, _: &Last, _: &mut Window, cx: &mut Context<Self>) {
        let rows = &self.rows;
        let last = list::last_enabled(rows.len(), |i| rows[i].disabled);
        self.set_highlight(last, cx);
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.highlight {
            self.choose(index, window, cx);
        }
    }

    /// Tab / Shift-Tab: the list closes (focus returns to the trigger).
    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dismiss) = self.on_dismiss.clone() {
            window.defer(cx, move |window, cx| dismiss(window, cx));
        }
    }

    /// Printable keys jump to the next row starting with them.
    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.platform || keystroke.modifiers.control || keystroke.modifiers.alt {
            return;
        }
        let Some(ch) = keystroke.key_char.as_ref().and_then(|text| text.chars().next()).filter(|ch| !ch.is_control()) else {
            return;
        };
        let rows = &self.rows;
        let next = self.typeahead.type_char(ch, self.highlight, rows.len(), |i| {
            (!rows[i].disabled).then_some(rows[i].label.as_ref())
        });
        if next.is_some() {
            self.set_highlight(next, cx);
        }
        cx.stop_propagation();
    }

    fn render_row(&self, index: usize, cx: &mut Context<Self>) -> ListRow {
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let fg = theme.color.fg;
        let option = &self.rows[index];
        let checked = self.checked.as_ref() == Some(&option.value);
        let this = cx.entity().downgrade();
        let hover = this.clone();
        let label: gpui::AnyElement = match self.style {
            RowStyle::Combobox if !self.query.is_empty() => {
                let text = option.label.clone();
                let start = text.to_lowercase().find(&self.query.to_lowercase());
                // Lowercasing can change byte lengths (non-ASCII); highlight only when the match maps back cleanly.
                let range = start.map(|start| start..start + self.query.len()).filter(|range| text.is_char_boundary(range.end) && range.end <= text.len());
                let styled = match range {
                    Some(range) => StyledText::new(text).with_highlights([(
                        range,
                        HighlightStyle { font_weight: Some(FontWeight::SEMIBOLD), color: Some(fg), ..HighlightStyle::default() },
                    )]),
                    None => StyledText::new(text),
                };
                div().min_w_0().truncate().child(web_text(styled)).into_any_element()
            }
            RowStyle::Combobox => div().min_w_0().child(Text::new(option.label.clone()).size(TextSize::Md).truncate()).into_any_element(),
            RowStyle::Select | RowStyle::Plain => div().flex_none().child(Text::new(option.label.clone()).size(TextSize::Md)).into_any_element(),
        };
        ListRow::new((self.id.clone(), option.value.clone()))
            .highlighted(self.highlight == Some(index))
            .disabled(option.disabled)
            .on_hover(move |_, cx| {
                let _ = hover.update(cx, |list, cx| list.set_highlight(Some(index), cx));
            })
            .on_click(move |_, window, cx| {
                let _ = this.update(cx, |list, cx| list.choose(index, window, cx));
            })
            .when_some(option.icon.filter(|_| self.style != RowStyle::Plain), |this, icon| {
                this.child(div().flex_none().child(Icon::new(icon).size(sp(16.)).color(subtle)))
            })
            .child(label)
            .when_some(option.description.clone().filter(|_| self.style != RowStyle::Plain), |this, text| {
                this.child(div().flex_none().child(Text::new(text).size(TextSize::Sm).color(subtle)))
            })
            .when(checked && self.style != RowStyle::Plain, |this| {
                this.child(div().flex_1()).child(div().flex_none().child(Icon::new(IconName::Check).size(sp(14.)).color(fg)))
            })
    }
}

impl Focusable for OptionList {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus.clone().unwrap_or_else(|| cx.focus_handle())
    }
}

impl Render for OptionList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_width = self.anchor.bounds().map(|bounds| bounds.size.width);
        let mut blocks = Vec::with_capacity(self.rows.len() + self.labels.len() + 1);
        let mut labels = self.labels.iter().peekable();
        for index in 0..self.rows.len() {
            if let Some((_, label)) = labels.next_if(|(start, _)| *start == index) {
                blocks.push(GroupLabel::new(label.clone()).into_any_element());
            }
            blocks.push(self.render_row(index, cx).into_any_element());
        }
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let md = theme.text.md;
        if self.rows.is_empty()
            && let Some(text) = self.empty_text.clone()
        {
            blocks.push(div().px(sp(10.)).py(sp(8.)).child(Text::new(text).size(TextSize::Md).color(subtle)).into_any_element());
        }

        let mut base = div()
            .id(self.id.clone())
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            // A press in the tray must not move focus out of a Combobox / TagInput input (web `onMouseDown
            // preventDefault`); the overlay layer would otherwise take focus and the input's blur close the list.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
        if let Some(focus) = &self.focus {
            base = base
                .track_focus(focus)
                .key_context(keys::LISTBOX)
                .on_action(cx.listener(Self::on_up))
                .on_action(cx.listener(Self::on_down))
                .on_action(cx.listener(Self::on_first))
                .on_action(cx.listener(Self::on_last))
                .on_action(cx.listener(Self::on_confirm))
                .on_action(cx.listener(Self::on_cancel))
                .on_key_down(cx.listener(Self::on_key_down));
        }
        let theme = cx.theme();
        Surface::on(base, theme.panels.tray.clone(), theme.radius.tray)
            .panel(true)
            .flex()
            .flex_col()
            .p(px(theme.inset.tray_pad)) // web: `p-hz-tray-pad`
            .when_some(min_width, |this, width| this.min_w(width))
            .when_some(self.max_height, |this, height| this.max_h(px(height)))
            .text_color(theme.color.fg)
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .children(blocks)
    }
}
