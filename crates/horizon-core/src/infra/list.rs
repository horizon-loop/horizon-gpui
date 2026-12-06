//! The shared look of every list and menu (web `inputs/list.ts`, GPUIX `inputs/list.tsx`): rows in a raised tray
//! whose highlighted row sinks like a pressed keycap, mono-caps group labels, and the roving-highlight helpers that
//! menus, selects, comboboxes and the command palette move their highlight with.
//!
//! Rows are not tab stops: the list owns focus and moves the highlight with the arrow keys
//! ([`move_highlight`], [`Typeahead`]).

use crate::sp;
use crate::components::{Text, TextSize};
use crate::surface::Surface;
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use smallvec::SmallVec;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Web `opacity-45` (`lib/disabled.ts`, ruling R41).
pub const DISABLED_OPACITY: f32 = 0.45;

/// Row size: menu/list rows (36px comfortable) or command-palette results (40px, roomier).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListRowVariant {
    #[default]
    List,
    Palette,
}

impl ListRowVariant {
    pub fn height(self, cx: &App) -> f32 {
        let space = &cx.theme().space;
        match self {
            ListRowVariant::List => space.list_row,
            ListRowVariant::Palette => space.palette_row,
        }
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type HoverHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// One list or menu row: `h-hz-list-row`, `px-2.5`, `gap-2`, `text-hz-md`; highlighted, it is raised
/// (`depth.highlight`, the keycap recipe). Menus that glide one highlight behind their rows leave `highlighted` off and
/// paint [`row_highlight`] themselves.
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    highlighted: bool,
    disabled: bool,
    danger: bool,
    variant: ListRowVariant,
    on_click: Option<ClickHandler>,
    on_hover: Option<HoverHandler>,
    children: SmallVec<[AnyElement; 4]>,
}

impl ListRow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        ListRow {
            id: id.into(),
            highlighted: false,
            disabled: false,
            danger: false,
            variant: ListRowVariant::List,
            on_click: None,
            on_hover: None,
            children: SmallVec::new(),
        }
    }

    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Destructive: `danger-fg` text and icons, never a fill.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn variant(mut self, variant: ListRowVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The pointer moved onto the row: lists move their highlight here.
    pub fn on_hover(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Rc::new(handler));
        self
    }

    /// A text label that fills the row and truncates.
    pub fn label(self, text: impl Into<SharedString>) -> Self {
        self.child(div().flex_1().min_w_0().child(Text::new(text).size(TextSize::Md).truncate()))
    }
}

impl ParentElement for ListRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// The raised face of a highlighted row (`depth.highlight`), `height` px tall, filling its parent's width.
pub fn row_highlight(height: f32, cx: &App) -> Surface {
    let theme = cx.theme();
    crate::surface::surface(theme.depth.highlight.clone(), theme.radius.key).height(height).w_full()
}

impl RenderOnce for ListRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let height = self.variant.height(cx);
        let (gap, pad) = match self.variant {
            ListRowVariant::List => (8., 10.),
            ListRowVariant::Palette => (12., 12.),
        };
        let fg = if self.danger { theme.color.danger_fg } else { theme.color.fg };
        let sunk = self.highlighted && !self.disabled;
        let interactive = !self.disabled;
        let on_click = self.on_click.filter(|_| interactive);
        let on_hover = self.on_hover.filter(|_| interactive);
        let text = theme.text.md;

        div()
            .debug_selector(|| format!("hz-list-row:{}", self.id))
            .id(self.id)
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(sp(gap))
            .h(px(height))
            .px(sp(pad))
            .rounded(px(theme.radius.key))
            .text_color(fg)
            .text_size(px(text.size))
            .line_height(px(text.line_height))
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            .when(sunk, |this| this.child(div().absolute().inset_0().child(row_highlight(height, cx))))
            .when_some(on_click, |this, handler| this.on_click(move |event, window, cx| handler(event, window, cx)))
            .when_some(on_hover, |this, handler| {
                this.on_hover(move |hovered, window, cx| {
                    if *hovered {
                        handler(window, cx)
                    }
                })
            })
            .children(self.children)
    }
}

/// Mono-caps section header inside a list or menu (web `GROUP_LABEL`: `hz-caps text-hz-xs text-hz-fg-subtle px-2.5
/// pt-2 pb-1`). Untracked: labels repeat inside lists (see the skill's caps rule).
#[derive(IntoElement)]
pub struct GroupLabel {
    label: SharedString,
    trailing: Option<AnyElement>,
}

/// Height of a [`GroupLabel`]: 8 + 14 + 4.
pub const GROUP_LABEL_HEIGHT: f32 = 26.;

impl GroupLabel {
    pub fn new(label: impl Into<SharedString>) -> Self {
        GroupLabel { label: label.into(), trailing: None }
    }

    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }
}

impl RenderOnce for GroupLabel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let subtle = cx.theme().color.fg_subtle;
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(GROUP_LABEL_HEIGHT))
            .px(sp(10.))
            .pt(sp(8.))
            .pb(sp(4.))
            .child(Text::new(self.label).size(TextSize::Xs).caps().color(subtle))
            .children(self.trailing)
    }
}

/// The next enabled index from `current` stepping by `delta` (±1), wrapping around; `None` when nothing is enabled.
/// From no highlight, +1 lands on the first enabled row and −1 on the last.
pub fn move_highlight(current: Option<usize>, delta: isize, count: usize, is_disabled: impl Fn(usize) -> bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let count_i = count as isize;
    let mut index = match current {
        Some(index) => index as isize,
        None if delta > 0 => -1,
        None => count_i,
    };
    for _ in 0..count {
        index = (index + delta).rem_euclid(count_i);
        if !is_disabled(index as usize) {
            return Some(index as usize);
        }
    }
    None
}

/// First enabled index (Home).
pub fn first_enabled(count: usize, is_disabled: impl Fn(usize) -> bool) -> Option<usize> {
    move_highlight(None, 1, count, is_disabled)
}

/// Last enabled index (End).
pub fn last_enabled(count: usize, is_disabled: impl Fn(usize) -> bool) -> Option<usize> {
    move_highlight(None, -1, count, is_disabled)
}

/// Type-to-select: keys typed within a second build a prefix; the match search starts after the current row so
/// pressing the same letter again cycles through rows starting with it (WAI-ARIA menu typeahead).
#[derive(Default)]
pub struct Typeahead {
    query: String,
    last: Option<Instant>,
}

const TYPEAHEAD_RESET: Duration = Duration::from_secs(1);

impl Typeahead {
    /// Feeds one typed character; returns the row to highlight. `label(i)` is `None` for rows without a label or
    /// that are disabled.
    pub fn type_char<'a>(
        &mut self,
        ch: char,
        current: Option<usize>,
        count: usize,
        label: impl Fn(usize) -> Option<&'a str>,
    ) -> Option<usize> {
        if self.last.is_none_or(|at| at.elapsed() > TYPEAHEAD_RESET) {
            self.query.clear();
        }
        self.last = Some(Instant::now());
        self.query.extend(ch.to_lowercase());
        // Repeating one letter cycles through the rows starting with it.
        let repeated = self.query.chars().all(|c| self.query.starts_with(c));
        let needle: String = if repeated { self.query.chars().take(1).collect() } else { self.query.clone() };
        let start = current.map_or(0, |i| if repeated || needle.chars().count() == 1 { i + 1 } else { i });
        (0..count).map(|offset| (start + offset) % count.max(1)).find(|&i| {
            label(i).is_some_and(|text| text.to_lowercase().starts_with(&needle))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_skips_disabled_and_wraps() {
        let disabled = |i: usize| i == 1;
        assert_eq!(move_highlight(None, 1, 4, disabled), Some(0));
        assert_eq!(move_highlight(Some(0), 1, 4, disabled), Some(2));
        assert_eq!(move_highlight(Some(3), 1, 4, disabled), Some(0));
        assert_eq!(move_highlight(Some(0), -1, 4, disabled), Some(3));
        assert_eq!(move_highlight(None, -1, 4, disabled), Some(3));
        assert_eq!(move_highlight(Some(0), 1, 3, |_| true), None);
        assert_eq!(last_enabled(4, |i| i == 3), Some(2));
    }

    #[test]
    fn typeahead_prefix_and_cycle() {
        let labels = ["Copy path", "Copy link", "Delete", "Duplicate"];
        let label = |i: usize| Some(labels[i]);
        let mut typeahead = Typeahead::default();
        assert_eq!(typeahead.type_char('c', None, 4, label), Some(0));
        assert_eq!(typeahead.type_char('c', Some(0), 4, label), Some(1));
        let mut typeahead = Typeahead::default();
        assert_eq!(typeahead.type_char('d', None, 4, label), Some(2));
        assert_eq!(typeahead.type_char('u', Some(2), 4, label), Some(3));
    }
}
