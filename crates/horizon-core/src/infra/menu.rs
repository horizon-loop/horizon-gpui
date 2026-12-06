//! Menus: [`MenuItem`] data and the [`MenuPanel`] that shows it (web `overlays/Menu.tsx` on Radix menus, GPUIX
//! `overlays/Menu.tsx`). DropdownMenu, ContextMenu, Select, Combobox and the command palette build on it.
//!
//! ```text
//!   tray (hz-tray rounded-hz-tray p-2, min-w 240)
//!     one raised highlight (`depth.highlight`), gliding between rows (web useGlide: translateY over dur-2, ease-out)
//!     rows: [lead slot 16] label … shortcut [chevron]     separators: a 1px groove line centred in 18px
//! ```
//!
//! Each level (the root and every open submenu) is one small entity in its own overlay layer, so the highlight
//! glide re-renders that panel only. Submenus open beside their row (right, start, 4px gap, -8px align offset so
//! the first rows line up) on hover or Right/Enter; a keyboard-opened submenu takes focus and highlights its first
//! row. Keys go to the focused level: Up/Down (wrapping, skipping disabled), Home/End, Enter/Space select, Right
//! opens a submenu, Left closes one, letters jump (typeahead), Tab closes the whole menu, Escape closes the top level
//! (overlay host). Selecting an item closes the whole menu, restores focus to where it was, then runs the item's
//! callback.

use crate::sp;
use super::anchor::{Align, Anchor, AnchorTarget, Placement, Side};
use super::list::{self, GROUP_LABEL_HEIGHT, GroupLabel, ListRow, Typeahead};
use super::overlay::{self, CloseReason, Overlay, OverlayId};
use crate::components::{Icon, IconName, Text, TextSize};
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, AppContext, Context, ElementId, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyBinding, KeyDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity,
    Window, actions, div, prelude::FluentBuilder, px,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

actions!(horizon_menu, [
    /// Down.
    SelectNext,
    /// Up.
    SelectPrev,
    /// Home.
    SelectFirst,
    /// End.
    SelectLast,
    /// Enter / Space: select the highlighted row (opens a submenu).
    Confirm,
    /// Right: open the highlighted submenu.
    OpenSubmenu,
    /// Left: close this submenu.
    CloseSubmenu,
    /// Tab: close the whole menu.
    CloseMenu
]);

pub(super) const CONTEXT: &str = "HzMenu";

pub(super) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("up", SelectPrev, context),
        KeyBinding::new("home", SelectFirst, context),
        KeyBinding::new("end", SelectLast, context),
        KeyBinding::new("enter", Confirm, context),
        KeyBinding::new("space", Confirm, context),
        KeyBinding::new("right", OpenSubmenu, context),
        KeyBinding::new("left", CloseSubmenu, context),
        KeyBinding::new("tab", CloseMenu, context),
        KeyBinding::new("shift-tab", CloseMenu, context),
    ]);
}

/// Web menu min width.
pub const MIN_WIDTH: f32 = 240.;
/// Separator block: a 1px groove line centred in 18px.
const SEPARATOR_HEIGHT: f32 = 18.;

type Select = Rc<dyn Fn(&mut Window, &mut App)>;
type Change<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

#[derive(Clone)]
enum Kind {
    Action { on_select: Option<Select> },
    Checkbox { checked: bool, on_change: Option<Change<bool>> },
    Radio { value: SharedString, options: Rc<[(SharedString, SharedString)]>, on_change: Option<Change<SharedString>> },
    Submenu { items: Rc<[MenuItem]> },
    Separator,
    Label,
}

/// One entry of a menu. Build with [`MenuItem::action`], [`MenuItem::checkbox`], [`MenuItem::radio`],
/// [`MenuItem::submenu`], [`MenuItem::separator`] or [`MenuItem::label`], then the optional builders.
#[derive(Clone)]
pub struct MenuItem {
    id: SharedString,
    label: SharedString,
    kind: Kind,
    icon: Option<IconName>,
    shortcut: Option<SharedString>,
    disabled: bool,
    danger: bool,
    default_open: bool,
}

impl MenuItem {
    fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, kind: Kind) -> Self {
        MenuItem {
            id: id.into(),
            label: label.into(),
            kind,
            icon: None,
            shortcut: None,
            disabled: false,
            danger: false,
            default_open: false,
        }
    }

    /// A command row.
    pub fn action(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, Kind::Action { on_select: None })
    }

    /// A row with a check mark while `checked`; selecting it reports the toggled value.
    pub fn checkbox(id: impl Into<SharedString>, label: impl Into<SharedString>, checked: bool) -> Self {
        Self::new(id, label, Kind::Checkbox { checked, on_change: None })
    }

    /// A radio group: one row per `(value, label)` option, a dot on `value`.
    pub fn radio<V: Into<SharedString>, L: Into<SharedString>>(
        id: impl Into<SharedString>,
        value: impl Into<SharedString>,
        options: impl IntoIterator<Item = (V, L)>,
    ) -> Self {
        let options = options.into_iter().map(|(value, label)| (value.into(), label.into())).collect();
        Self::new(id, "", Kind::Radio { value: value.into(), options, on_change: None })
    }

    pub fn submenu(id: impl Into<SharedString>, label: impl Into<SharedString>, items: impl Into<Rc<[MenuItem]>>) -> Self {
        Self::new(id, label, Kind::Submenu { items: items.into() })
    }

    pub fn separator(id: impl Into<SharedString>) -> Self {
        Self::new(id, "", Kind::Separator)
    }

    /// A mono-caps group label.
    pub fn label(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self::new(id, label, Kind::Label)
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shortcut text shown at the end of the row (`⌘⇧C`).
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Destructive: danger text and icon colour.
    pub fn danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    /// Submenu rows: open this row's submenu as soon as its panel shows (web Sub `defaultOpen`), as if the pointer
    /// had opened it: the row highlighted, the submenu's rows not, focus staying on this level.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Action rows: runs after the menu closed.
    pub fn on_select(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        if let Kind::Action { on_select } = &mut self.kind {
            *on_select = Some(Rc::new(listener));
        }
        self
    }

    /// Checkbox rows: the toggled value. Radio groups: use [`MenuItem::on_value_change`].
    pub fn on_checked_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        if let Kind::Checkbox { on_change, .. } = &mut self.kind {
            *on_change = Some(Rc::new(listener));
        }
        self
    }

    /// Radio groups: the selected option's value.
    pub fn on_value_change(mut self, listener: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        if let Kind::Radio { on_change, .. } = &mut self.kind {
            *on_change = Some(Rc::new(listener));
        }
        self
    }

    fn has_lead(&self) -> bool {
        match self.kind {
            Kind::Checkbox { .. } | Kind::Radio { .. } => true,
            Kind::Action { .. } | Kind::Submenu { .. } => self.icon.is_some(),
            Kind::Separator | Kind::Label => false,
        }
    }
}

/// A row the highlight lands on: `item` index, radio option index.
#[derive(Clone, Copy)]
struct Row {
    item: usize,
    option: Option<usize>,
    top: f32,
}

enum Block {
    Row(usize),
    Separator,
    Label(usize),
}

/// Shared by every level of one menu.
struct Tree {
    root: Cell<Option<OverlayId>>,
}

struct OpenSub {
    row: usize,
    overlay: OverlayId,
    panel: Entity<MenuPanel>,
}

/// The highlight's vertical glide between rows.
#[derive(Default)]
struct Glide {
    from: f32,
    to: f32,
    start: Option<Instant>,
    /// Seconds (`dur-2`).
    duration: f32,
}

/// One menu level (see the module docs). Open a menu with [`open_menu`].
pub struct MenuPanel {
    items: Rc<[MenuItem]>,
    rows: Vec<Row>,
    blocks: Vec<Block>,
    lead: bool,
    /// Anchor per row (submenu rows anchor their panel).
    anchors: Vec<Anchor>,
    highlight: Option<usize>,
    glide: Glide,
    focus: FocusHandle,
    typeahead: Typeahead,
    sub: Option<OpenSub>,
    /// A `default_open` submenu row still to open (needs its row's bounds, so after the first paint).
    pending_open: Option<usize>,
    tree: Rc<Tree>,
    /// This level's overlay (submenus): Left closes it.
    own: Option<OverlayId>,
    is_root: bool,
    /// Shown in place ([`MenuPanel::inline`]), not floating: keeps the solid tray under panel glass.
    inline: bool,
}

impl MenuPanel {
    fn new(items: Rc<[MenuItem]>, tree: Rc<Tree>, is_root: bool, highlight_first: bool, cx: &mut Context<Self>) -> Self {
        let row_height = cx.theme().space.list_row;
        let mut rows = Vec::new();
        let mut blocks = Vec::new();
        let mut top = 0.;
        for (index, item) in items.iter().enumerate() {
            match &item.kind {
                Kind::Separator => {
                    blocks.push(Block::Separator);
                    top += SEPARATOR_HEIGHT;
                }
                Kind::Label => {
                    blocks.push(Block::Label(index));
                    top += GROUP_LABEL_HEIGHT;
                }
                Kind::Radio { options, .. } => {
                    for option in 0..options.len() {
                        blocks.push(Block::Row(rows.len()));
                        rows.push(Row { item: index, option: Some(option), top });
                        top += row_height;
                    }
                }
                _ => {
                    blocks.push(Block::Row(rows.len()));
                    rows.push(Row { item: index, option: None, top });
                    top += row_height;
                }
            }
        }
        let lead = items.iter().any(MenuItem::has_lead);
        let anchors = rows.iter().map(|_| Anchor::new()).collect();
        let mut panel = MenuPanel {
            items,
            rows,
            blocks,
            lead,
            anchors,
            highlight: None,
            glide: Glide::default(),
            focus: cx.focus_handle(),
            typeahead: Typeahead::default(),
            sub: None,
            pending_open: None,
            tree,
            own: None,
            is_root,
            inline: false,
        };
        if highlight_first {
            panel.highlight = list::first_enabled(panel.rows.len(), |i| panel.is_disabled(i));
        }
        panel.pending_open = panel.rows.iter().position(|row| {
            let item = &panel.items[row.item];
            item.default_open && !item.disabled && matches!(item.kind, Kind::Submenu { .. })
        });
        panel
    }

    /// A panel shown in place instead of in an overlay (specimens, docs): keys and pointer work the same; selecting
    /// runs the item and closes nothing. Build with `cx.new(|cx| MenuPanel::inline(items, cx))`.
    pub fn inline(items: impl Into<Rc<[MenuItem]>>, cx: &mut Context<Self>) -> Self {
        MenuPanel { inline: true, ..MenuPanel::new(items.into(), Rc::new(Tree { root: Cell::new(None) }), true, false, cx) }
    }

    /// The highlighted row: `(item id, radio option value)`.
    pub fn highlighted(&self) -> Option<(SharedString, Option<SharedString>)> {
        let row = self.rows[self.highlight?];
        let item = &self.items[row.item];
        let option = match (&item.kind, row.option) {
            (Kind::Radio { options, .. }, Some(option)) => Some(options[option].0.clone()),
            _ => None,
        };
        Some((item.id.clone(), option))
    }

    /// The open submenu's panel.
    pub fn submenu(&self) -> Option<&Entity<MenuPanel>> {
        self.sub.as_ref().map(|sub| &sub.panel)
    }

    fn is_disabled(&self, row: usize) -> bool {
        self.items[self.rows[row].item].disabled
    }

    fn row_label(&self, row: usize) -> &str {
        let row = self.rows[row];
        let item = &self.items[row.item];
        match (&item.kind, row.option) {
            (Kind::Radio { options, .. }, Some(option)) => &options[option].1,
            _ => &item.label,
        }
    }

    fn set_highlight(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        if self.highlight == row {
            return;
        }
        let reduced = cx.theme().reduced_motion;
        let duration = cx.theme().duration.d2;
        match (self.highlight, row) {
            (Some(from), Some(to)) if !reduced => {
                let current = self.glide_top().0.unwrap_or(self.rows[from].top);
                self.glide = Glide { from: current, to: self.rows[to].top, start: Some(Instant::now()), duration };
            }
            (_, Some(to)) => self.glide = Glide { from: self.rows[to].top, to: self.rows[to].top, start: None, duration },
            _ => {}
        }
        self.highlight = row;
        cx.notify();
    }

    /// The highlight's top now, and whether it is still moving.
    fn glide_top(&self) -> (Option<f32>, bool) {
        let Some(row) = self.highlight else { return (None, false) };
        let Some(start) = self.glide.start else { return (Some(self.rows[row].top), false) };
        let duration = self.glide.duration;
        let t = (start.elapsed().as_secs_f32() / duration).min(1.);
        let eased = 1. - (1. - t).powi(3);
        (Some(self.glide.from + (self.glide.to - self.glide.from) * eased), t < 1.)
    }

    fn move_by(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let next = list::move_highlight(self.highlight, delta, self.rows.len(), |i| self.is_disabled(i));
        self.highlight_from_keyboard(next, window, cx);
    }

    fn highlight_from_keyboard(&mut self, row: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.sub.as_ref().is_some_and(|sub| Some(sub.row) != row) {
            self.close_sub(window, cx);
        }
        self.set_highlight(row, cx);
    }

    fn on_select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        self.move_by(1, window, cx);
    }

    fn on_select_prev(&mut self, _: &SelectPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.move_by(-1, window, cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, window: &mut Window, cx: &mut Context<Self>) {
        let row = list::first_enabled(self.rows.len(), |i| self.is_disabled(i));
        self.highlight_from_keyboard(row, window, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, window: &mut Window, cx: &mut Context<Self>) {
        let row = list::last_enabled(self.rows.len(), |i| self.is_disabled(i));
        self.highlight_from_keyboard(row, window, cx);
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.highlight {
            self.select(row, true, window, cx);
        }
    }

    fn on_open_submenu(&mut self, _: &OpenSubmenu, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.highlight.filter(|&row| matches!(self.items[self.rows[row].item].kind, Kind::Submenu { .. })) {
            self.open_sub(row, true, window, cx);
        }
    }

    fn on_close_submenu(&mut self, _: &CloseSubmenu, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(own) = self.own.filter(|_| !self.is_root) {
            overlay::close(own, window, cx);
        }
    }

    fn on_close_menu(&mut self, _: &CloseMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tree(window, cx);
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
            return;
        }
        let Some(ch) = keystroke.key_char.as_deref().and_then(|text| {
            let mut chars = text.chars();
            chars.next().filter(|ch| chars.next().is_none() && !ch.is_whitespace() && !ch.is_control())
        }) else {
            return;
        };
        let current = self.highlight;
        let count = self.rows.len();
        let mut typeahead = std::mem::take(&mut self.typeahead);
        let found = typeahead.type_char(ch, current, count, |i| (!self.is_disabled(i)).then(|| self.row_label(i)));
        self.typeahead = typeahead;
        if let Some(row) = found {
            self.highlight_from_keyboard(Some(row), window, cx);
        }
        cx.stop_propagation();
    }

    fn hover_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) && self.sub.as_ref().is_none_or(|sub| sub.row != row) {
            window.focus(&self.focus, cx);
        }
        self.set_highlight(Some(row), cx);
        let item = &self.items[self.rows[row].item];
        match item.kind {
            Kind::Submenu { .. } if !item.disabled => self.open_sub(row, false, window, cx),
            _ => self.close_sub(window, cx),
        }
    }

    /// The pointer left the rows: the highlight rests on an open submenu's row, otherwise hides.
    fn leave(&mut self, cx: &mut Context<Self>) {
        let rest = self.sub.as_ref().map(|sub| sub.row);
        self.set_highlight(rest, cx);
    }

    fn close_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(root) = self.tree.root.get() {
            overlay::close(root, window, cx);
        }
    }

    fn close_sub(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sub) = self.sub.take() {
            overlay::close(sub.overlay, window, cx);
            cx.notify();
        }
    }

    fn open_sub(&mut self, row: usize, keyboard: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sub) = self.sub.as_ref().filter(|sub| sub.row == row) {
            if keyboard {
                let panel = sub.panel.clone();
                panel.update(cx, |panel, cx| {
                    let first = list::first_enabled(panel.rows.len(), |i| panel.is_disabled(i));
                    panel.set_highlight(first, cx);
                });
                let focus = panel.read(cx).focus.clone();
                window.focus(&focus, cx);
            }
            return;
        }
        self.close_sub(window, cx);
        let Kind::Submenu { items } = &self.items[self.rows[row].item].kind else { return };
        let items = items.clone();
        let tree = self.tree.clone();
        let panel = cx.new(|cx| MenuPanel::new(items, tree, false, keyboard, cx));
        let focus = panel.read(cx).focus.clone();
        let parent: WeakEntity<Self> = cx.entity().downgrade();
        let placement = Placement { side: Side::Right, align: Align::Start, offset: 4., align_offset: -cx.theme().inset.tray_pad, margin: 8. };
        let overlay = Overlay::anchored(&self.anchors[row], panel.clone())
            .placement(placement)
            .focus(&focus)
            .take_focus(keyboard)
            .on_close(move |_, window, cx| {
                // The parent may be the one closing it (mid-update): settle its state after this effect. A submenu
                // closed by Escape, Left or an outside press leaves the parent pointing at a closed layer.
                let parent = parent.clone();
                window.defer(cx, move |window, cx| {
                    let _ = parent.update(cx, |parent, cx| {
                        if parent.sub.as_ref().is_some_and(|sub| !overlay::is_open(sub.overlay, window, cx)) {
                            parent.sub = None;
                            cx.notify();
                        }
                    });
                });
            });
        let Some(id) = overlay::open(overlay, window, cx) else { return };
        panel.update(cx, |panel, _| panel.own = Some(id));
        self.sub = Some(OpenSub { row, overlay: id, panel });
        cx.notify();
    }

    fn select(&mut self, row: usize, keyboard: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_disabled(row) {
            return;
        }
        let Row { item, option, .. } = self.rows[row];
        let item = self.items[item].clone();
        match item.kind {
            Kind::Submenu { .. } => {
                self.set_highlight(Some(row), cx);
                self.open_sub(row, keyboard, window, cx);
            }
            Kind::Action { on_select } => {
                self.close_tree(window, cx);
                if let Some(listener) = on_select {
                    listener(window, cx);
                }
            }
            Kind::Checkbox { checked, on_change } => {
                self.close_tree(window, cx);
                if let Some(listener) = on_change {
                    listener(!checked, window, cx);
                }
            }
            Kind::Radio { options, on_change, .. } => {
                self.close_tree(window, cx);
                if let (Some(listener), Some(option)) = (on_change, option) {
                    listener(options[option].0.clone(), window, cx);
                }
            }
            Kind::Separator | Kind::Label => {}
        }
    }

    fn render_row(&self, row_index: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, subtle, fg) = (theme.color.fg_muted, theme.color.fg_subtle, theme.color.fg);
        let row = self.rows[row_index];
        let item = &self.items[row.item];
        let slot = || div().flex().flex_none().items_center().justify_center().size(sp(16.));
        let lead: Option<AnyElement> = match (&item.kind, row.option) {
            (Kind::Checkbox { checked, .. }, _) => {
                Some(slot().when(*checked, |this| this.child(Icon::new(IconName::Check).size(sp(16.)).color(fg))).into_any_element())
            }
            (Kind::Radio { value, options, .. }, Some(option)) => Some(
                slot()
                    .when(options[option].0 == *value, |this| this.child(div().size(sp(6.)).rounded_full().bg(fg)))
                    .into_any_element(),
            ),
            _ => match item.icon {
                Some(icon) => {
                    let icon = Icon::new(icon).size(sp(16.));
                    let icon = if item.danger { icon } else { icon.color(muted) };
                    Some(slot().child(icon).into_any_element())
                }
                None => self.lead.then(|| slot().into_any_element()),
            },
        };
        let id: ElementId = match row.option {
            Some(option) => (item.id.clone(), option).into(),
            None => item.id.clone().into(),
        };
        let this = cx.entity().downgrade();
        let (hover, click) = (this.clone(), this);
        let element = ListRow::new(id)
            .disabled(item.disabled)
            .danger(item.danger)
            .on_hover(move |window, cx| {
                let _ = hover.update(cx, |panel, cx| panel.hover_row(row_index, window, cx));
            })
            .on_click(move |_, window, cx| {
                let _ = click.update(cx, |panel, cx| panel.select(row_index, false, window, cx));
            })
            .children(lead)
            .label(SharedString::from(self.row_label(row_index).to_owned()))
            .when_some(item.shortcut.clone(), |this, shortcut| {
                this.child(div().flex_none().pl(sp(24.)).child(Text::new(shortcut).size(TextSize::Sm).mono().color(subtle)))
            })
            .when(matches!(item.kind, Kind::Submenu { .. }), |this| {
                this.child(Icon::new(IconName::ChevronRight).size(sp(16.)).color(subtle))
            });
        self.anchors[row_index].track(element).into_any_element()
    }
}

impl Focusable for MenuPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for MenuPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pending_open.is_some() {
            // After this frame: the row has bounds once painted, and overlays must not change while rendering.
            cx.defer_in(window, |panel, window, cx| {
                let Some(row) = panel.pending_open else { return };
                if panel.anchors[row].bounds().is_none() {
                    cx.notify();
                    return;
                }
                panel.pending_open = None;
                panel.set_highlight(Some(row), cx);
                panel.open_sub(row, false, window, cx);
            });
        }
        let row_height = cx.theme().space.list_row;
        let (top, moving) = self.glide_top();
        if moving {
            window.request_animation_frame();
        } else if self.glide.start.is_some() {
            self.glide.start = None;
        }
        let theme = cx.theme();
        let groove = theme.depth.groove;
        let base = div()
            .id("hz-menu")
            .debug_selector(|| "hz-menu".into())
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_prev))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::on_open_submenu))
            .on_action(cx.listener(Self::on_close_submenu))
            .on_action(cx.listener(Self::on_close_menu))
            .on_key_down(cx.listener(Self::on_key_down));
        let blocks: Vec<AnyElement> = self
            .blocks
            .iter()
            .map(|block| match *block {
                Block::Row(row) => self.render_row(row, cx),
                Block::Separator => div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(SEPARATOR_HEIGHT))
                    .px(sp(10.))
                    .child(div().w_full().h(px(1.)).bg(groove))
                    .into_any_element(),
                Block::Label(item) => GroupLabel::new(self.items[item].label.clone()).into_any_element(),
            })
            .collect();
        let theme = cx.theme();
        let depth = if self.inline { theme.depth.tray.clone() } else { theme.panels.tray.clone() };
        crate::surface::Surface::on(base, depth, theme.radius.tray)
            .panel(!self.inline)
            .flex()
            .flex_col()
            .min_w(px(MIN_WIDTH))
            .p(px(theme.inset.tray_pad)) // web: `p-hz-tray-pad`
            .text_color(theme.color.fg)
            .child(
                div()
                    .id("hz-menu-rows")
                    .relative()
                    .flex()
                    .flex_col()
                    .on_hover(cx.listener(|panel, hovered: &bool, _, cx| {
                        if !*hovered {
                            panel.leave(cx);
                        }
                    }))
                    .when_some(top, |this, top| {
                        this.child(
                            div().absolute().left_0().right_0().top(px(top)).h(px(row_height)).child(list::row_highlight(row_height, cx)),
                        )
                    })
                    .children(blocks),
            )
    }
}

/// Opens a menu of `items` against `target` (an [`Anchor`] for dropdowns, a window point for context menus).
/// `highlight_first`: opened from the keyboard, the first enabled row starts highlighted. A press inside
/// `keep_open_on` (the trigger) is not outside: the trigger toggles the menu itself. `on_close` runs once when the
/// whole menu closed. Returns the root overlay and its panel.
pub fn open_menu(
    target: impl Into<AnchorTarget>,
    items: impl Into<Rc<[MenuItem]>>,
    options: MenuOptions,
    window: &mut Window,
    cx: &mut App,
) -> Option<(OverlayId, Entity<MenuPanel>)> {
    let tree = Rc::new(Tree { root: Cell::new(None) });
    let items = items.into();
    let panel = cx.new(|cx| MenuPanel::new(items, tree.clone(), true, options.highlight_first, cx));
    let focus = panel.read(cx).focus.clone();
    let overlay = match target.into() {
        AnchorTarget::Element(anchor) => Overlay::anchored(&anchor, panel.clone()).placement(options.placement),
        AnchorTarget::Point(point) => Overlay::at(point, panel.clone()),
    };
    let overlay = overlay.focus(&focus).on_close({
        let on_close = options.on_close.clone();
        move |reason, window, cx| {
            if let Some(listener) = &on_close {
                listener(reason, window, cx);
            }
        }
    });
    let overlay = match &options.keep_open_on {
        Some(anchor) => overlay.keep_open_on(anchor),
        None => overlay,
    };
    let id = overlay::open(overlay, window, cx)?;
    tree.root.set(Some(id));
    panel.update(cx, |panel, _| panel.own = Some(id));
    Some((id, panel))
}

/// Options of [`open_menu`].
#[derive(Clone)]
pub struct MenuOptions {
    pub placement: Placement,
    pub highlight_first: bool,
    pub keep_open_on: Option<Anchor>,
    pub on_close: Option<Rc<dyn Fn(CloseReason, &mut Window, &mut App)>>,
}

impl Default for MenuOptions {
    /// Below the anchor, start-aligned, 6px gap, 8px from the window edges (web `sideOffset={6}
    /// collisionPadding={8}`).
    fn default() -> Self {
        MenuOptions { placement: Placement::default(), highlight_first: false, keep_open_on: None, on_close: None }
    }
}
