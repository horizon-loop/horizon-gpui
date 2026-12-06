//! `EditorTabs` (web `shell/EditorTabs.tsx`; GPUIX `shell/EditorTabs.tsx`): the open-files strip above the editor.
//!
//! Web: `flex h-10 shrink-0 items-center gap-1 px-1.5`; a horizontal scroller (no scrollbar) holding the tabs
//! (`gap-0.5`), then the trailing `actions`. Tab: `relative inline-flex h-[30px] items-center gap-[7px]
//! rounded-hz-control pl-3 pr-7 text-hz-base`, a 14px file icon (kind, else from the label's extension), the label
//! (italic for preview tabs); selected `bg-hz-key-down shadow-hz-key-down text-hz-fg`, others `fg-muted` with
//! `hover:bg-hz-hover-2 hover:text-hz-fg`. The 16px slot at the right holds a pin (pinned tabs, never closable), a 6px
//! `fg-subtle` dirty dot (hidden while the tab is hovered or focused) and the close button (`Close` 12px, `fg-subtle`,
//! `hover:bg-hz-hover-2 hover:text-hz-fg`), shown on hover/focus and always on the selected clean tab. Clipped edges
//! fade over 20px (the web masks the scroller; GPUI has no mask, so a gradient of `fade_color`, default `surface`,
//! is laid over the clipped edge, as in GPUIX).
//!
//! Keys (a roving tablist): one tab stop (the focused tab, else the selected one); Left/Right move focus (clamped),
//! Home/End jump; Enter/Space select; Delete or Backspace close the focused closable tab and move focus to the next tab
//! (the previous one when the last closed). The selected tab is scrolled into view.
//!
//! Value flow (the `TextField` pattern): the entity holds the selection; `default_active` seeds it, `set_active` sets it
//! without an echo, user changes go to `on_active_change` and [`EditorTabsEvent::Activate`]. Closing is the owner's
//! job: `on_close` / [`EditorTabsEvent::Close`] report the request; update the tabs with `set_tabs`. Hover repaints only
//! this entity, so embed it `.cached(..)` (height 40) beside the editor.

use horizon_core::sp;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use horizon_core::components::text::exact_line;
use horizon_core::components::{FileIcon, FileKind, Icon, IconName, file_kind_from_name};
use horizon_core::{ActiveTheme, Surface, interaction};
use std::collections::HashMap;
use std::rc::Rc;

/// One open file (web `EditorTab`).
#[derive(Clone, Debug, PartialEq)]
pub struct EditorTab {
    pub id: SharedString,
    pub label: SharedString,
    /// Derived from the label's extension when `None`.
    pub kind: Option<FileKind>,
    /// Unsaved changes: a dot that turns into the close button on hover.
    pub dirty: bool,
    /// Shows a pin; cannot be closed.
    pub pinned: bool,
    /// Opened by a single click: italic.
    pub preview: bool,
}

impl EditorTab {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        EditorTab { id: id.into(), label: label.into(), kind: None, dirty: false, pinned: false, preview: false }
    }

    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn preview(mut self, preview: bool) -> Self {
        self.preview = preview;
        self
    }
}

/// What [`EditorTabs`] reports to `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorTabsEvent {
    Activate(SharedString),
    Close(SharedString),
}

type Listener = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Actions = Rc<dyn Fn(&mut Window, &mut App) -> Vec<AnyElement>>;

const FADE: f32 = 20.;
/// Tabs within this many px outside the visible strip still render (smooth sideways scrolling).
const OVERSCAN: f32 = 160.;
const GROUP: &str = "hz-editor-tab";
/// Tab box: `pl-3`, the 14px icon, `gap-[7px]`, the label, `pr-7` (the 16px slot sits in the right padding).
const TAB_PAD_L: f32 = 12.;
const TAB_ICON: f32 = 14.;
const TAB_GAP: f32 = 7.;
const TAB_PAD_R: f32 = 28.;
/// Scroller `gap-0.5` between tabs.
const STRIP_GAP: f32 = 2.;

pub struct EditorTabs {
    id: ElementId,
    tabs: Vec<EditorTab>,
    active: Option<SharedString>,
    focus: HashMap<SharedString, FocusHandle>,
    scroll: ScrollHandle,
    /// Clipped on the (left, right) as of the last prepaint.
    fade: (bool, bool),
    /// The selection changed: scroll it into view on the next render.
    reveal: bool,
    /// The tab ids laid out last frame (the scroll handle's child boxes belong to them).
    laid_out: Vec<SharedString>,
    actions: Option<Actions>,
    fade_color: Option<gpui::Hsla>,
    on_active_change: Option<Listener>,
    on_close: Option<Listener>,
}

impl EventEmitter<EditorTabsEvent> for EditorTabs {}

impl EditorTabs {
    pub fn new(id: impl Into<ElementId>, tabs: impl IntoIterator<Item = EditorTab>, _cx: &mut Context<Self>) -> Self {
        let tabs: Vec<EditorTab> = tabs.into_iter().collect();
        let active = tabs.first().map(|t| t.id.clone());
        EditorTabs {
            id: id.into(),
            tabs,
            active,
            focus: HashMap::new(),
            scroll: ScrollHandle::new(),
            fade: (false, false),
            reveal: true,
            laid_out: Vec::new(),
            actions: None,
            fade_color: None,
            on_active_change: None,
            on_close: None,
        }
    }

    pub fn default_active(mut self, id: impl Into<SharedString>) -> Self {
        self.active = Some(id.into());
        self
    }

    /// Trailing slot after the tabs (split, overflow menu); called each render.
    pub fn actions<E: IntoElement>(mut self, actions: impl Fn(&mut Window, &mut App) -> Vec<E> + 'static) -> Self {
        self.actions = Some(Rc::new(move |window, cx| actions(window, cx).into_iter().map(IntoElement::into_any_element).collect()));
        self
    }

    /// The colour clipped edges fade into. Default `surface`.
    pub fn fade_color(mut self, color: gpui::Hsla) -> Self {
        self.fade_color = Some(color);
        self
    }

    pub fn on_active_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_active_change = Some(Rc::new(f));
        self
    }

    /// Called by the close button, or Delete / Backspace on the focused tab, right after the event is handled (so it
    /// may call `set_tabs` on this entity).
    pub fn on_close(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn tabs(&self) -> &[EditorTab] {
        &self.tabs
    }

    pub fn active(&self) -> Option<&SharedString> {
        self.active.as_ref()
    }

    /// Replaces the tabs; a selection that is gone falls back to the first tab.
    pub fn set_tabs(&mut self, tabs: impl IntoIterator<Item = EditorTab>, cx: &mut Context<Self>) {
        self.tabs = tabs.into_iter().collect();
        if !self.active.as_ref().is_some_and(|a| self.tabs.iter().any(|t| &t.id == a)) {
            self.active = self.tabs.first().map(|t| t.id.clone());
        }
        let ids: Vec<&SharedString> = self.tabs.iter().map(|t| &t.id).collect();
        self.focus.retain(|id, _| ids.contains(&id));
        self.reveal = true;
        cx.notify();
    }

    /// Controlled update: no event, no listener call.
    pub fn set_active(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if self.active != id {
            self.active = id;
            self.reveal = true;
            cx.notify();
        }
    }

    fn select(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.active.as_ref() == Some(id) {
            return;
        }
        self.active = Some(id.clone());
        self.reveal = true;
        cx.emit(EditorTabsEvent::Activate(id.clone()));
        if let Some(f) = self.on_active_change.clone() {
            f(id, window, cx);
        }
        cx.notify();
    }

    fn close(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(EditorTabsEvent::Close(id.clone()));
        // After this update ends, so the owner can `set_tabs` on this entity from the listener.
        if let Some(f) = self.on_close.clone() {
            let id = id.clone();
            window.defer(cx, move |window, cx| f(&id, window, cx));
        }
    }

    fn handle(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.focus.entry(id.clone()).or_insert_with(|| cx.focus_handle()).clone()
    }

    fn focused(&self, window: &Window) -> Option<usize> {
        self.tabs.iter().position(|t| self.focus.get(&t.id).is_some_and(|h| h.is_focused(window)))
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let Some(at) = self.focused(window) else { return };
        let key = event.keystroke.key.as_str();
        if key == "delete" || key == "backspace" {
            let tab = &self.tabs[at];
            if tab.pinned || self.on_close.is_none() {
                return;
            }
            cx.stop_propagation();
            let next = self.tabs.get(at + 1).or_else(|| at.checked_sub(1).and_then(|i| self.tabs.get(i))).map(|t| t.id.clone());
            let id = tab.id.clone();
            if let Some(next) = &next {
                let handle = self.handle(next, cx);
                window.focus(&handle, cx);
            }
            self.close(&id, window, cx);
            return;
        }
        if let Some(to) = crate::util::roving(key, "right", "left", at, self.tabs.len(), |_| false) {
            cx.stop_propagation();
            let id = self.tabs[to].id.clone();
            let handle = self.handle(&id, cx);
            window.focus(&handle, cx);
            self.scroll.scroll_to_item(to);
            cx.notify();
        }
    }

    fn render_tab(&mut self, index: usize, stop: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tab = self.tabs[index].clone();
        let handle = self.handle(&tab.id, cx);
        let focused = handle.is_focused(window);
        let ring = focused && window.last_input_was_keyboard();
        let selected = self.active.as_ref() == Some(&tab.id);
        let theme = cx.theme();
        let c = theme.color;
        let radius = theme.radius.control;
        let chip = theme.radius.chip;
        let base = theme.text.base;
        let closable = !tab.pinned;
        let kind = tab.kind.unwrap_or_else(|| file_kind_from_name(&tab.label));
        let tab_id: ElementId = (self.id.clone(), tab.id.clone()).into();
        let slot = || div().absolute().right(px(6.)).top(px(7.)).size(sp(16.)).flex().items_center().justify_center().rounded(px(chip));
        let pin = tab.pinned.then(|| slot().child(Icon::new(IconName::Pin).size(sp(12.)).color(c.fg_subtle)));
        let dot = (tab.dirty && !tab.pinned && !focused).then(|| {
            slot().group_hover(GROUP, |s| s.opacity(0.)).child(div().size(sp(6.)).rounded_full().bg(c.fg_subtle))
        });
        let close = closable.then(|| {
            let shown = (selected && !tab.dirty) || focused;
            let (hover, fg) = (c.hover_2, c.fg);
            let id = tab.id.clone();
            let selector = tab.id.clone();
            slot()
                .id((self.id.clone(), SharedString::from(format!("{}-close", tab.id))))
                .debug_selector(move || format!("tab-{selector}-close"))
                .text_color(c.fg_subtle)
                .cursor_pointer()
                .when(!shown, |this| this.opacity(0.))
                .group_hover(GROUP, |s| s.opacity(1.))
                .hover(move |s| s.bg(hover).text_color(fg))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.close(&id, window, cx);
                }))
                .child(Icon::new(IconName::Close).size(sp(12.)))
        });
        let id = tab.id.clone();
        let (hover, fg) = (c.hover_2, c.fg);
        // Labels at their exact advance (GPUI ceils text widths; a strip of tabs would drift a px per tab).
        let label = if tab.preview {
            crate::util::exact_italic(tab.label.clone(), base.size, window)
        } else {
            exact_line(tab.label.clone(), base.size, window)
        };
        let label = div().flex().min_w_0().overflow_hidden().child(label);
        let selector = tab.id.clone();
        let el = div()
            .id(tab_id)
            .debug_selector(move || format!("tab-{selector}"))
            .group(GROUP)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(TAB_GAP))
            .h(sp(30.))
            .pl(sp(TAB_PAD_L))
            .pr(sp(TAB_PAD_R))
            .rounded(px(radius))
            .text_size(px(base.size))
            .line_height(px(base.line_height))
            .text_color(if selected { c.fg } else { c.fg_muted })
            .track_focus(&handle.tab_stop(stop))
            .cursor_pointer()
            .when(!selected, |this| this.hover(move |s| s.bg(hover).text_color(fg)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.select(&id, window, cx)))
            .child(FileIcon::new(kind).size(TAB_ICON))
            .child(label)
            .children(pin)
            .children(dot)
            .children(close)
            .when(ring, |this| this.child(interaction::focus_ring(radius, c.focus_ring)));
        if selected {
            Surface::on(el, theme.depth.highlight.clone(), radius).into_any_element()
        } else {
            el.into_any_element()
        }
    }
}

impl Render for EditorTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_index = self.active.as_ref().and_then(|a| self.tabs.iter().position(|t| &t.id == a));
        let revealing = std::mem::take(&mut self.reveal);
        if revealing && let Some(index) = active_index {
            self.scroll.scroll_to_item(index);
        }
        let stop = self.focused(window).or(active_index).or((!self.tabs.is_empty()).then_some(0));
        // Horizontal virtualization: a tab that lies well outside the scroller's viewport renders as an empty box of
        // its width (layout and `scroll_to_item` unchanged); the selected, focused and tab-stop tabs always render.
        // When the tab ids are the ones laid out last frame, the boxes are last frame's. Otherwise (the first frame,
        // new tabs) each tab is placed by the width `render_tab` gives it (padding, icon, gap and the label's shaped
        // advance; shaping a short label is a few µs, building the tab is far more). While revealing the selected tab,
        // the viewport is where `scroll_to_item` moves it this frame (the least scroll that shows the tab whole), once
        // the scroller has been laid out: before that gpui does not scroll (`scroll_to_active_item` needs the overflow
        // and bounds the first layout records, gpui `elements/div.rs:4337-4377, 2447`), and the window's width stands
        // in for the unknown viewport width.
        let ids: Vec<SharedString> = self.tabs.iter().map(|t| t.id.clone()).collect();
        let measured = ids == self.laid_out;
        let view = self.scroll.bounds();
        let laid_out = view.size.width > px(0.);
        let view_width = f32::from(if laid_out { view.size.width } else { window.viewport_size().width });
        let boxes: Vec<Option<(f32, f32)>> = if measured {
            (0..self.tabs.len())
                .map(|i| self.scroll.bounds_for_item(i).map(|b| (f32::from(b.left() - view.left()), f32::from(b.size.width))))
                .collect()
        } else {
            let size = px(cx.theme().text.base.size);
            let mut left = 0.;
            self.tabs
                .iter()
                .map(|tab| {
                    let mut style = window.text_style();
                    if tab.preview {
                        style.font_style = gpui::FontStyle::Italic;
                    }
                    let run = style.to_run(tab.label.len());
                    let label = f32::from(window.text_system().shape_line(tab.label.clone(), size, &[run], None).width);
                    let width = TAB_PAD_L + TAB_ICON + TAB_GAP + label + TAB_PAD_R;
                    let tab_box = (left, width);
                    left += width + STRIP_GAP;
                    Some(tab_box)
                })
                .collect()
        };
        let mut scrolled = -f32::from(self.scroll.offset().x);
        if laid_out && revealing && let Some((left, width)) = active_index.and_then(|i| boxes[i]) {
            if left < scrolled {
                scrolled = left;
            } else if left + width > scrolled + view_width {
                scrolled = left + width - view_width;
            }
        }
        let (from, to) = (scrolled - OVERSCAN, scrolled + view_width + OVERSCAN);
        let focused = self.focused(window);
        let tabs: Vec<AnyElement> = (0..self.tabs.len())
            .map(|i| {
                let keep = Some(i) == stop || Some(i) == active_index || Some(i) == focused;
                let Some((left, width)) = boxes[i].filter(|_| !keep) else {
                    return self.render_tab(i, stop == Some(i), window, cx);
                };
                if left + width < from || left > to {
                    return div().flex_none().w(px(width)).h(sp(30.)).into_any_element();
                }
                self.render_tab(i, stop == Some(i), window, cx)
            })
            .collect();
        self.laid_out = ids;
        let actions = self.actions.clone().map(|f| f(window, cx));
        let theme = cx.theme();
        let fade_color = self.fade_color.unwrap_or(theme.color.surface);
        let (left, right) = self.fade;
        let edge = |left: bool| {
            let clear = fade_color.opacity(0.);
            let gradient = if left {
                linear_gradient(90., linear_color_stop(fade_color, 0.), linear_color_stop(clear, 1.))
            } else {
                linear_gradient(270., linear_color_stop(fade_color, 0.), linear_color_stop(clear, 1.))
            };
            let edge = div().absolute().top_0().bottom_0().w(px(FADE)).bg(gradient);
            if left { edge.left_0() } else { edge.right_0() }
        };
        let scroll = self.scroll.clone();
        let rendered_offset = -f32::from(self.scroll.offset().x);
        let entity = cx.entity().downgrade();
        let scroller = div()
            .id((self.id.clone(), "scroller"))
            .flex()
            .flex_1()
            .min_w_0()
            .h(sp(40.))
            .items_center()
            .gap(sp(2.))
            .overflow_x_scroll()
            // A vertical wheel over the strip scrolls what contains it, not the tabs (web `overflow-x-auto`).
            .restrict_scroll_to_axis()
            .track_scroll(&self.scroll)
            .on_key_down(cx.listener(Self::on_key))
            .children(tabs);
        let strip = div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h(sp(40.))
            .child(scroller)
            .when(left, |this| this.child(edge(true)))
            .when(right, |this| this.child(edge(false)))
            // After the scroller's prepaint its offset and extent are known: re-render only when a fade flips.
            .on_children_prepainted(move |_, _, cx| {
                let offset = -f32::from(scroll.offset().x);
                let max = f32::from(scroll.max_offset().x);
                let next = (offset > 1., offset < max - 1.);
                let _ = entity.update(cx, |this, cx| {
                    // A reveal applied in this prepaint moved the offset after the tabs were rendered: draw once more.
                    if this.fade != next || offset != rendered_offset {
                        this.fade = next;
                        cx.notify();
                    }
                });
            });
        div()
            .flex()
            .flex_none()
            .w_full()
            .items_center()
            .gap(sp(4.))
            .h(sp(40.))
            .px(sp(6.))
            .child(strip)
            .children(actions.map(|actions| div().flex().flex_none().items_center().gap(sp(2.)).children(actions)))
    }
}
