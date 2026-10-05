//! `Sidebar` (web `overlays/Sidebar.tsx`; GPUIX `overlays/Sidebar.tsx`): app navigation with a header slot, grouped
//! rows under one gliding hover highlight, and a footer slot; collapses to an icons-only rail with tooltips.
//!
//! Look: `bg-hz-panel` with a right hairline, `w-60` (240) or `w-12` (48) with a `width` transition (`dur-3`,
//! `--hz-ease-out`); the header row `h-12 px-2 gap-1` holds the header slot and a small ghost `PanelLeft` icon button
//! (the rail stacks them, button on top); the nav `px-2 pb-2 gap-1` scrolls; section titles are `hz-caps text-hz-xs
//! fg-subtle px-2.5 pt-3 pb-1` (a horizontal groove in the rail); rows are `h-hz-list-row rounded-hz-key text-hz-base
//! gap-2.5 px-2.5` (nested `pl-8`, rail `justify-center px-0`), active `bg-hz-selected font-medium fg`, others
//! `fg-muted` → `fg` on hover, 16px icons, `text-hz-xs fg-subtle` badges, a 14px chevron turning 90 degrees on
//! parents; the footer `px-2 py-2` on a top hairline. One `bg-hz-key-down shadow-hz-key-down` highlight glides
//! (`dur-2`) to the hovered or focused row and fades out when the pointer leaves the nav (web `useGlide`).
//!
//! Stateful (an entity, the infra `TextField` pattern): it owns the active id, the collapsed flag, which parents are
//! open, the roving tab stop and the highlight. The owner hears `on_value_change` / `on_collapsed_change` and can
//! drive both with [`Sidebar::set_value`] / [`Sidebar::set_collapsed`]. Hover and glide frames re-render only this
//! entity (embed it with `.cached(..)` beside the page). Keys: one tab stop (the focused or active row), Up/Down move
//! focus (clamped), Home/End, Enter/Space activate (parents toggle open). The rail leaves out rows without an icon
//! and nested rows, as the web does.
//!
//! Beyond the web (a design tool's sidebar): [`SidebarItem::status`] (a still StatusDot at the row end),
//! [`SidebarItem::marked`] (painted active besides the value row), [`SidebarSection::action`] (a small ghost icon
//! button on the title row), nesting deeper than one level (14px more indent per level) and
//! [`Sidebar::set_sections`] for live rows.

use crate::collapsible::CAPS_TRACKING;
use crate::disclosure;
use crate::motion::{Transition, animate};
use gpui::{
    AnyElement, App, Bounds, Context, ElementId, FocusHandle, FontWeight, IntoElement, KeyDownEvent, ParentElement,
    Pixels, Render, SharedString, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::{Groove, Icon, IconButton, IconName, Kbd, KbdSize, Text, TextSize};
use horizon_core::infra::anchor::Side;
use horizon_core::infra::tooltip::Tooltip;
use horizon_core::{ActiveTheme, Size, Surface, interaction};
use horizon_data::{DotStatus, StatusDot};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

/// Expanded and rail widths (web `w-60` / `w-12`).
pub const SIDEBAR_WIDTH: f32 = 240.;
pub const SIDEBAR_RAIL_WIDTH: f32 = 48.;

#[derive(Clone)]
enum Badge {
    Text(SharedString),
    Keys(Rc<[SharedString]>),
}

/// One row; rows with children are parents that toggle open.
#[derive(Clone)]
pub struct SidebarItem {
    id: SharedString,
    label: SharedString,
    icon: Option<IconName>,
    badge: Option<Badge>,
    status: Option<DotStatus>,
    marked: bool,
    children: Vec<SidebarItem>,
    default_open: bool,
}

impl SidebarItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        SidebarItem {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            status: None,
            marked: false,
            children: Vec::new(),
            default_open: false,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Muted text at the end of the row (a count).
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(Badge::Text(badge.into()));
        self
    }

    /// Keycaps at the end of the row (web `badge={<Kbd keys/>}` + `shortcut`).
    pub fn shortcut<S: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.badge = Some(Badge::Keys(keys.into_iter().map(Into::into).collect()));
        self
    }

    /// A status dot at the end of the row (after the badge), StatusDot's look without the pulse: a sidebar row never
    /// animates by itself. Hidden in the rail.
    pub fn status(mut self, status: DotStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Painted like the active row whatever the value is (a second selection the owner tracks, e.g. the open chat
    /// beside the shown page).
    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = SidebarItem>) -> Self {
        self.children.extend(children);
        self
    }

    /// Start with the children shown.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
}

/// A group of rows, with an optional caps title and title-row action.
#[derive(Clone)]
pub struct SidebarSection {
    id: SharedString,
    title: Option<SharedString>,
    action: Option<SectionAction>,
    items: Vec<SidebarItem>,
}

/// A small ghost icon button at the end of a section's title row ("New chat" beside "Chats").
#[derive(Clone)]
struct SectionAction {
    id: SharedString,
    icon: IconName,
    label: SharedString,
    handler: ActionHandler,
}

impl SidebarSection {
    pub fn new(id: impl Into<SharedString>) -> Self {
        SidebarSection { id: id.into(), title: None, action: None, items: Vec::new() }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// An icon button at the end of the title row (shown with a title, not in the rail). `handler` runs outside the
    /// Sidebar's update, so it may update the Sidebar (`set_sections`, `set_value`).
    pub fn action(
        mut self,
        id: impl Into<SharedString>,
        icon: IconName,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(SectionAction { id: id.into(), icon, label: label.into(), handler: Rc::new(handler) });
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = SidebarItem>) -> Self {
        self.items.extend(items);
        self
    }
}

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

type Slot = Rc<dyn Fn(bool, &mut Window, &mut App) -> AnyElement + 'static>;
type ValueHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
type CollapsedHandler = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;

/// The gliding row highlight.
struct Glide {
    row: Option<SharedString>,
    top: Transition,
    height: f32,
    opacity: Transition,
}

pub struct Sidebar {
    id: ElementId,
    sections: Rc<[SidebarSection]>,
    value: Option<SharedString>,
    collapsed: bool,
    open: Vec<SharedString>,
    header: Option<Slot>,
    footer: Option<Slot>,
    on_value_change: Option<ValueHandler>,
    on_collapsed_change: Option<CollapsedHandler>,
    /// Roving tab stop: the row focus last moved to.
    focus_id: Option<SharedString>,
    handles: HashMap<SharedString, FocusHandle>,
    chevrons: HashMap<SharedString, Transition>,
    width: Transition,
    glide: Glide,
    /// Row bounds and the nav layer's origin from the last prepaint (window coordinates).
    rows: Rc<RefCell<HashMap<SharedString, Bounds<Pixels>>>>,
    nav_origin: Rc<Cell<gpui::Point<Pixels>>>,
    radius: f32,
}

impl Sidebar {
    pub fn new(id: impl Into<ElementId>, _cx: &mut Context<Self>) -> Self {
        Sidebar {
            id: id.into(),
            sections: Rc::from([]),
            value: None,
            collapsed: false,
            open: Vec::new(),
            header: None,
            footer: None,
            on_value_change: None,
            on_collapsed_change: None,
            focus_id: None,
            handles: HashMap::new(),
            chevrons: HashMap::new(),
            width: Transition::settled(SIDEBAR_WIDTH),
            glide: Glide { row: None, top: Transition::settled(0.), height: 0., opacity: Transition::settled(0.) },
            rows: Rc::new(RefCell::new(HashMap::new())),
            nav_origin: Rc::new(Cell::new(gpui::Point::default())),
            radius: 0.,
        }
    }

    /// The rows; parents marked `default_open` (at any depth) start open.
    pub fn sections(mut self, sections: impl IntoIterator<Item = SidebarSection>) -> Self {
        self.sections = sections.into_iter().collect();
        self.open = Vec::new();
        for section in self.sections.iter() {
            collect_open(&section.items, &[], &mut self.open);
        }
        self
    }

    /// Controlled update of the rows (live data: counts, statuses, rows coming and going). Value, collapsed state,
    /// focus and highlight stay; parents keep their open state, and parents new to the sidebar start as their
    /// `default_open` says. Reports nothing.
    pub fn set_sections(&mut self, sections: impl IntoIterator<Item = SidebarSection>, cx: &mut Context<Self>) {
        let sections: Rc<[SidebarSection]> = sections.into_iter().collect();
        let mut known = Vec::new();
        for section in self.sections.iter() {
            collect_ids(&section.items, &mut known);
        }
        let mut open: Vec<SharedString> = Vec::new();
        for section in sections.iter() {
            collect_open(&section.items, &known, &mut open);
        }
        for id in &self.open {
            if !open.contains(id) && sections.iter().any(|s| contains_id(&s.items, id)) {
                open.push(id.clone());
            }
        }
        self.sections = sections;
        self.open = open;
        cx.notify();
    }

    /// Initially active row.
    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self.width = Transition::settled(if collapsed { SIDEBAR_RAIL_WIDTH } else { SIDEBAR_WIDTH });
        self
    }

    /// Rounds the sidebar's corners (a rounded frame around it: GPUI clips to rectangles, so the panel rounds itself).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    /// Top slot, built each render for the current collapsed state.
    pub fn header(mut self, header: impl Fn(bool, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.header = Some(Rc::new(header));
        self
    }

    /// Bottom slot, built each render for the current collapsed state.
    pub fn footer(mut self, footer: impl Fn(bool, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.footer = Some(Rc::new(footer));
        self
    }

    pub fn on_value_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    pub fn on_collapsed_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    pub fn value(&self) -> Option<&SharedString> {
        self.value.as_ref()
    }

    pub fn collapsed(&self) -> bool {
        self.collapsed
    }

    /// Whether the parent row `id` shows its children.
    pub fn is_open(&self, id: &str) -> bool {
        self.open.iter().any(|o| o == id)
    }

    /// Controlled update of the active row; reports nothing.
    pub fn set_value(&mut self, id: impl Into<SharedString>, cx: &mut Context<Self>) {
        let id = id.into();
        if self.value.as_ref() != Some(&id) {
            self.value = Some(id);
            cx.notify();
        }
    }

    /// Controlled update of the collapsed flag (the width glides); reports nothing.
    pub fn set_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        if self.collapsed == collapsed {
            return;
        }
        self.collapsed = collapsed;
        let seconds = cx.theme().duration.d3;
        let target = if collapsed { SIDEBAR_RAIL_WIDTH } else { SIDEBAR_WIDTH };
        self.width.set(target, seconds, animate(cx), Instant::now());
        self.hide_highlight(cx);
        cx.notify();
    }

    /// The rows shown, in visual order (the keyboard order).
    pub fn visible_ids(&self) -> Vec<SharedString> {
        let mut ids = Vec::new();
        for section in self.sections.iter() {
            self.walk(&section.items, &mut ids);
        }
        ids
    }

    fn walk(&self, items: &[SidebarItem], ids: &mut Vec<SharedString>) {
        for item in items.iter().filter(|i| !self.collapsed || i.icon.is_some()) {
            ids.push(item.id.clone());
            if !self.collapsed && !item.children.is_empty() && self.is_open(&item.id) {
                self.walk(&item.children, ids);
            }
        }
    }

    fn tab_id(&self, visible: &[SharedString]) -> Option<SharedString> {
        [self.focus_id.as_ref(), self.value.as_ref()]
            .into_iter()
            .flatten()
            .find(|id| visible.contains(id))
            .cloned()
            .or_else(|| visible.first().cloned())
    }

    fn handle(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.handles.entry(id.clone()).or_insert_with(|| cx.focus_handle()).clone()
    }

    fn activate(&mut self, item: &SidebarItem, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_id = Some(item.id.clone());
        if !item.children.is_empty() && !self.collapsed {
            if let Some(i) = self.open.iter().position(|o| *o == item.id) {
                self.open.remove(i);
            } else {
                self.open.push(item.id.clone());
            }
            let seconds = cx.theme().duration.d1;
            let target = if self.is_open(&item.id) { 1. } else { 0. };
            let animate = animate(cx);
            self.chevrons.entry(item.id.clone()).or_insert_with(|| Transition::settled(1. - target)).set(
                target,
                seconds,
                animate,
                Instant::now(),
            );
        } else if self.value.as_ref() != Some(&item.id) {
            self.value = Some(item.id.clone());
            if let Some(handler) = self.on_value_change.clone() {
                handler(&item.id, window, cx);
            }
        }
        cx.notify();
    }

    fn toggle_collapsed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.collapsed;
        self.set_collapsed(next, cx);
        if let Some(handler) = self.on_collapsed_change.clone() {
            handler(&next, window, cx);
        }
    }

    /// Glides the highlight to `id`'s row (appears in place when hidden).
    fn move_highlight(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        let Some(row) = self.rows.borrow().get(id).copied() else { return };
        let origin = self.nav_origin.get();
        let top = (row.origin.y - origin.y) / px(1.);
        let height = row.size.height / px(1.);
        let visible = self.glide.opacity.value_at(Instant::now()) > 0. && self.glide.row.is_some();
        if self.glide.row.as_ref() == Some(id) && visible && self.glide.top.value_at(Instant::now()) == top {
            return;
        }
        let d2 = cx.theme().duration.d2;
        let animate = animate(cx);
        let now = Instant::now();
        self.glide.top.set(top, d2, animate && visible, now);
        self.glide.height = height;
        self.glide.opacity.set(1., d2, animate, now);
        self.glide.row = Some(id.clone());
        cx.notify();
    }

    fn hide_highlight(&mut self, cx: &mut Context<Self>) {
        if self.glide.row.take().is_some() {
            let d2 = cx.theme().duration.d2;
            self.glide.opacity.set(0., d2, animate(cx), Instant::now());
            cx.notify();
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.alt || k.modifiers.control || k.modifiers.platform {
            return;
        }
        let visible = self.visible_ids();
        let Some(last) = visible.len().checked_sub(1) else { return };
        let current = visible
            .iter()
            .position(|id| self.handles.get(id).is_some_and(|h| h.is_focused(window)))
            .or_else(|| self.tab_id(&visible).and_then(|t| visible.iter().position(|id| *id == t)));
        let Some(current) = current else { return };
        let to = match k.key.as_str() {
            "down" => (current + 1).min(last),
            "up" => current.saturating_sub(1),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        cx.stop_propagation();
        let id = visible[to].clone();
        self.focus_id = Some(id.clone());
        let handle = self.handle(&id, cx);
        window.focus(&handle, cx);
        self.move_highlight(&id, cx);
        cx.notify();
    }

    fn row(&mut self, item: &SidebarItem, depth: usize, tab_id: Option<&SharedString>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let collapsed = self.collapsed;
        let has_kids = !item.children.is_empty();
        let open = has_kids && self.is_open(&item.id);
        let active = item.marked || self.value.as_ref() == Some(&item.id);
        let handle = self.handle(&item.id, cx);
        let focused = handle.is_focused(window);
        let focus_visible = focused && window.last_input_was_keyboard();
        let now = Instant::now();
        let turn = match self.chevrons.get_mut(&item.id) {
            Some(t) => t.progress(window, now),
            None => if open { 1. } else { 0. },
        };

        let theme = cx.theme();
        let c = theme.color;
        let base = theme.text.base;
        let radius = theme.radius.key;
        let row_height = theme.space.list_row;
        let (fg, muted, selected) = (c.fg, c.fg_muted, c.selected);
        let id_part: ElementId = (self.id.clone(), item.id.clone()).into();
        let rows = self.rows.clone();
        let row_key = item.id.clone();

        let button = div()
            .id(id_part.clone())
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(row_height))
            .rounded(px(radius))
            .text_size(px(base.size))
            .line_height(px(base.line_height))
            .cursor_pointer()
            .when(collapsed, |this| this.justify_center())
            .when(!collapsed, |this| this.gap(px(10.)).px(px(10.)))
            // Nested rows: `pl-8`, each level deeper 14px more.
            .when(!collapsed && depth > 0, |this| this.pl(px(32. + 14. * (depth - 1) as f32)))
            .when(active, |this| this.bg(selected).font_weight(FontWeight::MEDIUM).text_color(fg))
            .when(!active, |this| this.text_color(muted).hover(move |s| s.text_color(fg)))
            .track_focus(&handle.clone().tab_stop(tab_id == Some(&item.id)))
            .on_hover(cx.listener({
                let id = item.id.clone();
                move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.move_highlight(&id, cx);
                    }
                }
            }))
            .on_click(cx.listener({
                let item = item.clone();
                move |this, _, window, cx| this.activate(&item, window, cx)
            }))
            .children(item.icon.map(|icon| Icon::new(icon).size(px(16.))))
            .when(!collapsed, |this| {
                this.child(div().flex_1().min_w_0().truncate().child(item.label.clone()))
                    .children(item.badge.clone().map(|badge| match badge {
                        Badge::Text(text) => Text::new(text)
                            .size(TextSize::Xs)
                            .weight(FontWeight::NORMAL)
                            .color(c.fg_subtle)
                            .into_any_element(),
                        Badge::Keys(keys) => Kbd::new(keys.iter().cloned()).size(KbdSize::Sm).into_any_element(),
                    }))
                    .children(item.status.map(|status| StatusDot::new(status).pulse(false)))
                    .when(has_kids, |this| {
                        this.child(disclosure::chevron(IconName::ChevronRight, 14., 90., turn).text_color(c.fg_subtle))
                    })
            })
            .when(focus_visible, |this| this.child(interaction::focus_ring(radius, c.focus_ring)));

        let button = if collapsed {
            Tooltip::new((self.id.clone(), format!("tip-{}", item.id)), item.label.clone())
                .side(Side::Right)
                .child(button)
                .into_any_element()
        } else {
            button.into_any_element()
        };
        let row = div()
            .flex()
            .flex_col()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(first) = bounds.first() {
                    rows.borrow_mut().insert(row_key.clone(), *first);
                }
            })
            .child(button);
        let kids: Vec<AnyElement> = if open && !collapsed {
            item.children.iter().map(|child| self.row(child, depth + 1, tab_id, window, cx)).collect()
        } else {
            Vec::new()
        };
        div()
            .flex()
            .flex_col()
            .child(row)
            .when(!kids.is_empty(), |this| this.child(div().flex().flex_col().gap(px(2.)).mt(px(2.)).children(kids)))
            .into_any_element()
    }
}

/// Ids of the parents under `items` (any depth) that start open: `default_open` and not in `known`.
fn collect_open(items: &[SidebarItem], known: &[SharedString], open: &mut Vec<SharedString>) {
    for item in items {
        if item.default_open && !item.children.is_empty() && !known.contains(&item.id) {
            open.push(item.id.clone());
        }
        collect_open(&item.children, known, open);
    }
}

fn collect_ids(items: &[SidebarItem], ids: &mut Vec<SharedString>) {
    for item in items {
        ids.push(item.id.clone());
        collect_ids(&item.children, ids);
    }
}

fn contains_id(items: &[SidebarItem], id: &SharedString) -> bool {
    items.iter().any(|item| item.id == *id || contains_id(&item.children, id))
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let width = self.width.progress(window, now);
        let glide_top = self.glide.top.progress(window, now);
        let glide_opacity = self.glide.opacity.progress(window, now);
        let collapsed = self.collapsed;
        let visible = self.visible_ids();
        let tab_id = self.tab_id(&visible);

        let header = self.header.clone().map(|slot| slot(collapsed, window, cx));
        let footer = self.footer.clone().map(|slot| slot(collapsed, window, cx));
        let sections = self.sections.clone();
        let mut groups = Vec::new();
        for section in sections.iter() {
            let items: Vec<&SidebarItem> = section.items.iter().filter(|i| !collapsed || i.icon.is_some()).collect();
            if items.is_empty() {
                continue;
            }
            let rows: Vec<AnyElement> = items.into_iter().map(|item| self.row(item, 0, tab_id.as_ref(), window, cx)).collect();
            groups.push((section.title.clone(), section.id.clone(), section.action.clone(), rows));
        }

        let toggle = IconButton::new((self.id.clone(), "collapse"), IconName::PanelLeft)
            .size(Size::Sm)
            .label(if collapsed { "Expand sidebar" } else { "Collapse sidebar" })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_collapsed(window, cx)));

        let theme = cx.theme();
        let c = theme.color;
        let key_down = theme.depth.key_down.clone();
        let radius = theme.radius.key;
        let xs = theme.text.xs;

        let header_row = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(px(48.))
            .px(px(8.))
            .when(collapsed, |this| this.flex_col_reverse().justify_center())
            .child(div().flex().min_w_0().flex_1().children(header))
            // The rail stacks header and button in the 48px row; CSS shrinks the 26px button box to 20px there (the
            // icon stays centred), so the button sits centred in a 20px slot.
            .map(|this| {
                if collapsed {
                    this.child(div().flex().flex_none().h(px(20.)).items_center().justify_center().child(toggle))
                } else {
                    this.child(toggle)
                }
            });

        let nav_origin = self.nav_origin.clone();
        let highlight = div().absolute().inset_0().when(self.glide.row.is_some() || glide_opacity > 0., |this| {
            this.child(
                div()
                    .absolute()
                    .left(px(8.))
                    .right(px(8.))
                    .top(px(glide_top))
                    .h(px(self.glide.height))
                    .opacity(glide_opacity)
                    .child(Surface::on(div().size_full(), key_down, radius).height(self.glide.height)),
            )
        });
        let action_h = Size::Sm.control_height(theme);
        let sections = groups.into_iter().map(|(title, id, action, rows)| {
            let title = title.map(|title| {
                if collapsed {
                    div().mx(px(8.)).my(px(8.)).child(Groove::horizontal()).into_any_element()
                } else {
                    // The action sits over the row's right end, centred on the caps line: the row keeps its height.
                    let action = action.map(|action| {
                        let handler = action.handler.clone();
                        div()
                            .absolute()
                            .right(px(2.))
                            .top(px(12. + xs.line_height / 2. - action_h / 2.))
                            .child(
                                IconButton::new((self.id.clone(), action.id.clone()), action.icon)
                                    .size(Size::Sm)
                                    .label(action.label.clone())
                                    .on_click(move |_, window, cx| handler(window, cx)),
                            )
                    });
                    div()
                        .relative()
                        .flex()
                        .px(px(10.))
                        .pt(px(12.))
                        .pb(px(4.))
                        .text_size(px(xs.size))
                        .line_height(px(xs.line_height))
                        .text_color(c.fg_subtle)
                        .child(Text::new(title).size(TextSize::Xs).caps().tracking(CAPS_TRACKING))
                        .children(action)
                        .into_any_element()
                }
            });
            div()
                .id((self.id.clone(), id))
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(title)
                .child(div().flex().flex_col().gap(px(2.)).children(rows))
        });
        let nav = div()
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(first) = bounds.first() {
                    nav_origin.set(first.origin);
                }
            })
            .id((self.id.clone(), "nav"))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(4.))
            .px(px(8.))
            .pb(px(8.))
            .overflow_y_scroll()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered {
                    this.hide_highlight(cx);
                }
            }))
            .on_key_down(cx.listener(Self::on_key))
            .child(highlight)
            .children(sections);

        let footer_row = div()
            .relative()
            .flex_none()
            .px(px(8.))
            .py(px(8.))
            .child(div().absolute().left_0().right_0().top_0().h(px(1.)).bg(c.line))
            .children(footer);

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .w(px(width))
            .overflow_hidden()
            .rounded(px(self.radius))
            .bg(c.panel)
            .child(header_row)
            .child(nav)
            .child(footer_row)
            .child(div().absolute().top(px(self.radius)).bottom(px(self.radius)).right_0().w(px(1.)).bg(c.line))
    }
}
