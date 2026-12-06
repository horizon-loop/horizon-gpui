//! `Toolbar`, `ToolbarSearch`, `ToolbarSeparator` (web `actions/Toolbar.tsx`; GPUIX `actions/Toolbar.tsx`).
//!
//! - `Toolbar`: a raised pill [`Tray`] (`w-fit`, padding `sm` 6 / `md` 8, gap 4) of keys. Keys default to round
//!   [`KeyLook::Ghost`] keys (HorizonUI 1.1): only a toggled-on key is raised, so the tray spends its depth once.
//!   Radix `Toolbar` semantics: the toolbar is one tab stop (the last focused item, else the first); arrow keys move
//!   focus between its keys and searches, wrapping, Home/End jump to the ends; disabled items are skipped. Its `size`
//!   is the default of every [`Key`] and [`ToolbarSearch`] inside (web `ToolbarContext`).
//! - `ToolbarSeparator`: the 1px vertical [`Groove`] between key groups, 4px clear on each side beyond the gap.
//! - `ToolbarSearch`: a sunken well pill (`hz-well`, key height, `pl-3.5 pr-1.5 gap-2.5`, `text-hz-md
//!   text-hz-fg-subtle`) with a search glyph, the placeholder and a shortcut [`Kbd`]. A button, not a text
//!   field: activating it opens the real search (a command palette) through `on_open`.

use horizon_core::sp;
use crate::key::{Key, KeyLook, KeyShape, KeySize, control_focus};
use crate::roving::Roving;
use gpui::{
    AnyElement, App, CursorStyle, ElementId, FocusHandle, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Refineable, RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use horizon_core::components::{Groove, Icon, IconName, Kbd, Tray, TrayPadding, TrayRadius};
use horizon_core::components::text::exact_line_with;
use horizon_core::interaction::ControlState;
use horizon_core::{ActiveTheme, Surface};
use smallvec::SmallVec;
use std::rc::Rc;

/// One thing in a toolbar. Keys and searches join the toolbar's size and roving focus; anything else is placed as is.
/// Unboxed on purpose: items are built each frame and moved once into the toolbar's `Vec`; a box would allocate per
/// key per frame.
#[allow(clippy::large_enum_variant)]
pub enum ToolbarItem {
    Key(Key),
    Search(ToolbarSearch),
    Separator(ToolbarSeparator),
    Element(AnyElement),
}

impl From<Key> for ToolbarItem {
    fn from(key: Key) -> Self {
        ToolbarItem::Key(key)
    }
}

impl From<ToolbarSearch> for ToolbarItem {
    fn from(search: ToolbarSearch) -> Self {
        ToolbarItem::Search(search)
    }
}

impl From<ToolbarSeparator> for ToolbarItem {
    fn from(separator: ToolbarSeparator) -> Self {
        ToolbarItem::Separator(separator)
    }
}

impl From<AnyElement> for ToolbarItem {
    fn from(element: AnyElement) -> Self {
        ToolbarItem::Element(element)
    }
}

#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    size: KeySize,
    aria_label: SharedString,
    items: Vec<ToolbarItem>,
    style: StyleRefinement,
}

impl Toolbar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Toolbar {
            id: id.into(),
            size: KeySize::Md,
            aria_label: "Tools".into(),
            items: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Key size of the items that set none, and the tray padding (`sm` 6, `md` 8).
    pub fn size(mut self, size: KeySize) -> Self {
        self.size = size;
        self
    }

    /// Accessible name (default "Tools").
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// A key, search, separator or any element (`.into_any_element()`).
    pub fn child(mut self, item: impl Into<ToolbarItem>) -> Self {
        self.items.push(item.into());
        self
    }

    pub fn children<I: Into<ToolbarItem>>(mut self, items: impl IntoIterator<Item = I>) -> Self {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }
}

impl Styled for Toolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Toolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Toolbar { id, size, aria_label, mut items, style } = self;
        // Roving stops: enabled keys and searches, by their own ids.
        let stops: SmallVec<[(usize, ElementId); 16]> = items
            .iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                ToolbarItem::Key(key) if !key.disabled => Some((at, key.id().clone())),
                ToolbarItem::Search(search) if !search.disabled => Some((at, search.id.clone())),
                _ => None,
            })
            .collect();
        let roving = Roving::new(&id, stops.iter().map(|(_, id)| id.clone()), None, window, cx);
        for (stop, (at, _)) in stops.iter().enumerate() {
            match &mut items[*at] {
                ToolbarItem::Key(key) => key.focus = Some(roving.handle(stop)),
                ToolbarItem::Search(search) => search.focus = Some(roving.handle(stop)),
                _ => {}
            }
        }
        let children = items.into_iter().map(|item| match item {
            ToolbarItem::Key(mut key) => {
                key.size = key.size.or(Some(size));
                key.shape = key.shape.or(Some(KeyShape::Round));
                key.look = key.look.or(Some(KeyLook::Ghost));
                key.into_any_element()
            }
            ToolbarItem::Search(mut search) => {
                search.size = search.size.or(Some(size));
                search.into_any_element()
            }
            ToolbarItem::Separator(separator) => separator.into_any_element(),
            ToolbarItem::Element(element) => element,
        });

        // Ghost keys sit closer than keycaps: their hover washes may touch, nothing else does.
        let mut tray = Tray::new()
            .padding(if size == KeySize::Sm { TrayPadding::Sm } else { TrayPadding::Md })
            .radius(TrayRadius::Full)
            .gap(sp(4.));
        tray.style().refine(&style);
        div()
            .id(id)
            .flex()
            .flex_none()
            .aria_label(aria_label)
            .on_key_down(roving.on_key_down())
            .child(tray.children(children))
    }
}

/// The divider between key groups (web `ToolbarSeparator` = vertical `Groove`).
#[derive(IntoElement, Default)]
pub struct ToolbarSeparator;

impl ToolbarSeparator {
    pub fn new() -> Self {
        ToolbarSeparator
    }
}

impl RenderOnce for ToolbarSeparator {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div().flex_none().mx(sp(4.)).child(Groove::vertical())
    }
}

type OpenHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ToolbarSearch {
    id: ElementId,
    placeholder: SharedString,
    shortcut: SmallVec<[SharedString; 3]>,
    width: f32,
    on_open: Option<OpenHandler>,
    disabled: bool,
    state: Option<ControlState>,
    size: Option<KeySize>,
    focus: Option<FocusHandle>,
}

impl ToolbarSearch {
    /// Placeholder "Search", 230px wide, no shortcut.
    pub fn new(id: impl Into<ElementId>) -> Self {
        ToolbarSearch {
            id: id.into(),
            placeholder: "Search".into(),
            shortcut: SmallVec::new(),
            width: 230.,
            on_open: None,
            disabled: false,
            state: None,
            size: None,
            focus: None,
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Keys of the shortcut keycap, e.g. `["⌘", "K"]`.
    pub fn shortcut<S: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.shortcut = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Width in px (default 230).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Click, Enter or Space: open the real search.
    pub fn on_open(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(handler));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Static focused look (mocks); the well has no hover or pressed look.
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Default: the toolbar's size, else `Md`.
    pub fn size(mut self, size: KeySize) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for ToolbarSearch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ToolbarSearch { id, placeholder, shortcut, width, on_open, disabled, state, size, focus } = self;
        let focus = (!disabled).then(|| control_focus(&id, focus, window, cx));
        let height = size.unwrap_or_default().edge(cx);
        let text_size = cx.theme().text.md.size;
        let label = exact_line_with(placeholder.clone(), text_size, None, Some(FontWeight::NORMAL), window);
        let theme = cx.theme();
        let c = &theme.color;
        let text = theme.text.md;
        let focused = focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused);

        let base = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(10.))
            .w(px(width))
            // web: pl-3.5
            .pl(sp(14.))
            .pr(sp(6.))
            .text_size(px(text.size))
            .line_height(px(text.line_height))
            .text_color(c.fg_subtle)
            .aria_label(placeholder)
            .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
            .when(disabled, |this| this.cursor(CursorStyle::OperationNotAllowed))
            .when_some(on_open.filter(|_| !disabled), |this, open| this.on_click(move |_, window, cx| open(window, cx)));
        Surface::on(base, theme.depth.well.clone(), height / 2.)
            .height(height)
            .focus_ring(focused.then_some(c.focus_ring))
            .faded(disabled.then_some(0.45))
            .child(Icon::new(IconName::Search).size(sp(16.)).color(c.fg_subtle))
            .child(div().flex_1().min_w_0().overflow_hidden().child(label))
            .child(Kbd::new(shortcut))
    }
}
