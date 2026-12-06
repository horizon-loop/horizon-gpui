//! `Tree` (web `data/Tree.tsx`; GPUIX `data/Tree.tsx`): a file and project tree with roving keyboard navigation, VCS
//! status colours, indent guides and a sunken hover highlight that glides between rows. Selection follows focus.
//!
//! Web: `relative flex flex-col gap-px px-1.5 py-1.5` (the 1px gap only between top-level nodes; a node's children sit
//! in its collapsible group); rows `h-hz-row gap-1.5 rounded-hz-chip pr-2 text-hz-base`, `padding-left: 12 + 16 ×
//! depth`, selected `bg-hz-selected` (`focused={false}`: `bg-hz-selected-inactive`), the status colour on the whole
//! row (deleted also struck through), disabled 45%; a 16px chevron slot (12px chevron, `fg-subtle`, turned 90° when
//! open), the file icon by kind (`folder` → `folder-open` when open), the label truncating, `meta` in `text-hz-xs
//! fg-subtle`. Indent guides: one 1px `line-soft` line per open group at `padding-left(depth) + 8`, spanning its
//! visible descendants. The highlight (`rounded-hz-chip bg-hz-key-down shadow-hz-key-down`) glides over dur-2.
//! Optional per node (SettingsLayout uses them): a small neutral `badge` after the label, `highlight` ranges on the
//! label (core [`Highlight`], a search match) and `no_icon` (web `icon: <></>`: no icon slot).
//!
//! Keys (the tree is one tab stop; the current row is the selection): Up/Down/Home/End move (skipping disabled rows),
//! Right expands, or moves to the first child; Left collapses, or moves to the parent; Enter activates, Space
//! selects; letters jump (typeahead: a repeated letter cycles, a longer prefix searches from the current row, 700 ms).
//! Click selects; double click toggles and activates; the chevron toggles.
//!
//! Rendering: the visible rows are a flat list rebuilt only when nodes or expansion change. Without
//! [`Tree::height`] they lay out as a plain column (the web box). With a height the rows are a `uniform_list`: only
//! rows in the viewport are built, so a 1,000-node tree costs what its visible rows cost. The highlight and the guides
//! are painted by the first built row (absolute layers offset from it, before its content), so they sit under every
//! row, as on the web, without one element per row. Deviation (virtualized only): no 1px gap between top-level nodes
//! (uniform rows).
//!
//! Value flow (the `TextField` pattern): the entity holds expansion and selection; `default_*` builders seed them,
//! `set_*` update them from the owner without an echo, user changes are reported through `on_*` and [`TreeEvent`].
//! Not ported: the expand/collapse height motion and the chevron rotation transition.

use horizon_core::sp;
use crate::util::{Glide, roving};
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    ParentElement, Render, ScrollStrategy, SharedString, Styled, UniformListScrollHandle, Window, div, prelude::*, px,
    uniform_list,
};
use horizon_core::interaction;
use horizon_core::motion;
use horizon_core::prelude::*;
use horizon_core::components::text::web_text;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// VCS status of a node (web `TreeNode["status"]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VcsStatus {
    #[default]
    None,
    Modified,
    Added,
    Deleted,
    Conflict,
    Ignored,
}

/// One node (web `TreeNode`).
#[derive(Clone, Debug, Default)]
pub struct TreeNode {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: FileKind,
    /// Overrides `kind`'s icon; drawn in the row colour.
    pub icon: Option<IconName>,
    pub children: Vec<TreeNode>,
    pub status: VcsStatus,
    pub meta: Option<SharedString>,
    pub disabled: bool,
    /// A small neutral badge after the label (web `badge`).
    pub badge: Option<SharedString>,
    /// Byte ranges of the label emphasised with [`Highlight`] (web `label: <Highlight ..>`).
    pub highlight: Vec<Range<usize>>,
    /// No icon slot (web `icon: <></>`).
    pub no_icon: bool,
}

impl TreeNode {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        TreeNode { id: id.into(), label: label.into(), ..Default::default() }
    }

    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = TreeNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }

    pub fn status(mut self, status: VcsStatus) -> Self {
        self.status = status;
        self
    }

    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A small neutral [`Badge`] after the label (web `badge`), e.g. a count.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Byte ranges of the label (on char boundaries) to emphasise with [`Highlight`] (a search match).
    pub fn highlight(mut self, ranges: impl IntoIterator<Item = Range<usize>>) -> Self {
        self.highlight = ranges.into_iter().collect();
        self
    }

    /// No icon slot at all (web `icon: <></>`): the label follows the chevron slot.
    pub fn no_icon(mut self) -> Self {
        self.no_icon = true;
        self
    }
}

/// What a [`Tree`] reports to `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    Select(SharedString),
    /// The open node ids after a toggle, in tree order.
    Expand(Vec<SharedString>),
    Activate(SharedString),
}

/// A node flattened into the arena.
struct Entry {
    node: TreeNode,
    depth: usize,
    children: Vec<usize>,
}

/// A visible row.
#[derive(Clone, Copy)]
struct Row {
    entry: usize,
    /// Visible index of the parent row.
    parent: Option<usize>,
    /// End (exclusive) of this row's visible descendants: `> index + 1` for an open group with rows.
    end: usize,
    /// Top-level gaps (`gap-px`) above this row.
    gaps: u32,
}

const INDENT_BASE: f32 = 12.;
const INDENT_STEP: f32 = 16.;
/// Tree padding (`px-1.5 py-1.5`) and the gap between top-level nodes (`gap-px`).
const PAD: f32 = 6.;
const GAP: f32 = 1.;
const TYPEAHEAD: Duration = Duration::from_millis(700);

type Listener<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

pub struct Tree {
    id: ElementId,
    entries: Vec<Entry>,
    roots: Vec<usize>,
    expanded: HashSet<SharedString>,
    selected: Option<SharedString>,
    rows: Vec<Row>,
    focused: bool,
    indent_guides: bool,
    height: Option<f32>,
    glide: Glide,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    typed: (String, Option<Instant>),
    on_select: Option<Listener<SharedString>>,
    on_expand: Option<Listener<Vec<SharedString>>>,
    on_activate: Option<Listener<SharedString>>,
}

impl EventEmitter<TreeEvent> for Tree {}

impl Tree {
    pub fn new(id: impl Into<ElementId>, nodes: impl IntoIterator<Item = TreeNode>, cx: &mut Context<Self>) -> Self {
        let mut tree = Tree {
            id: id.into(),
            entries: Vec::new(),
            roots: Vec::new(),
            expanded: HashSet::new(),
            selected: None,
            rows: Vec::new(),
            focused: true,
            indent_guides: true,
            height: None,
            glide: Glide::default(),
            focus: cx.focus_handle().tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            typed: (String::new(), None),
            on_select: None,
            on_expand: None,
            on_activate: None,
        };
        tree.load(nodes);
        tree
    }

    /// Open node ids at start.
    pub fn default_expanded<S: Into<SharedString>>(mut self, ids: impl IntoIterator<Item = S>) -> Self {
        self.expanded = ids.into_iter().map(Into::into).collect();
        self.rebuild();
        self
    }

    pub fn default_selected(mut self, id: impl Into<SharedString>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// `false` shows the inactive selection colour (web `focused`). Default true.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Default true.
    pub fn indent_guides(mut self, on: bool) -> Self {
        self.indent_guides = on;
        self
    }

    /// A viewport height in px: the rows scroll and are virtualized (`uniform_list`).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self.rebuild();
        self
    }

    pub fn on_select(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(listener));
        self
    }

    pub fn on_expanded_change(mut self, listener: impl Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static) -> Self {
        self.on_expand = Some(Rc::new(listener));
        self
    }

    pub fn on_activate(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(Rc::new(listener));
        self
    }

    pub fn selected(&self) -> Option<&SharedString> {
        self.selected.as_ref()
    }

    pub fn is_expanded(&self, id: &str) -> bool {
        self.expanded.contains(id)
    }

    /// Ids of the visible rows, top to bottom.
    pub fn visible_ids(&self) -> Vec<SharedString> {
        self.rows.iter().map(|row| self.entries[row.entry].node.id.clone()).collect()
    }

    /// Controlled update: emits nothing.
    pub fn set_selected(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if self.selected != id {
            self.selected = id;
            cx.notify();
        }
    }

    /// Controlled update: emits nothing.
    pub fn set_expanded<S: Into<SharedString>>(&mut self, ids: impl IntoIterator<Item = S>, cx: &mut Context<Self>) {
        self.expanded = ids.into_iter().map(Into::into).collect();
        self.rebuild();
        cx.notify();
    }

    pub fn set_focused(&mut self, focused: bool, cx: &mut Context<Self>) {
        if self.focused != focused {
            self.focused = focused;
            cx.notify();
        }
    }

    pub fn set_nodes(&mut self, nodes: impl IntoIterator<Item = TreeNode>, cx: &mut Context<Self>) {
        self.load(nodes);
        self.glide.set(None, None);
        cx.notify();
    }

    /// Height of the unvirtualized tree (definite size for `.cached(..)` embedding), or the viewport height.
    pub fn box_height(&self, cx: &App) -> f32 {
        if let Some(height) = self.height {
            return height;
        }
        let row = cx.theme().space.row;
        self.rows.len().checked_sub(1).map_or(2. * PAD, |last| self.top(last, row) + row + PAD)
    }

    fn load(&mut self, nodes: impl IntoIterator<Item = TreeNode>) {
        fn push(entries: &mut Vec<Entry>, mut node: TreeNode, depth: usize) -> usize {
            let children = std::mem::take(&mut node.children);
            let index = entries.len();
            entries.push(Entry { node, depth, children: Vec::new() });
            let kids: Vec<usize> = children.into_iter().map(|child| push(entries, child, depth + 1)).collect();
            entries[index].children = kids;
            index
        }
        self.entries.clear();
        self.roots = nodes.into_iter().map(|node| push(&mut self.entries, node, 0)).collect::<Vec<_>>();
        self.rebuild();
    }

    fn is_open(&self, entry: usize) -> bool {
        let entry = &self.entries[entry];
        !entry.children.is_empty() && !entry.node.disabled && self.expanded.contains(&entry.node.id)
    }

    /// Recomputes the visible rows, their tops and group spans.
    fn rebuild(&mut self) {
        let gap = u32::from(self.height.is_none());
        let mut rows = Vec::with_capacity(self.entries.len());
        let mut stack: Vec<(usize, Option<usize>)> = self.roots.iter().rev().map(|&r| (r, None)).collect();
        while let Some((entry, parent)) = stack.pop() {
            let index = rows.len();
            rows.push(Row { entry, parent, end: index + 1, gaps: 0 });
            if self.is_open(entry) {
                stack.extend(self.entries[entry].children.iter().rev().map(|&child| (child, Some(index))));
            }
        }
        // Spans: walk back so each row's end covers its descendants.
        for index in (0..rows.len()).rev() {
            if let Some(parent) = rows[index].parent {
                rows[parent].end = rows[parent].end.max(rows[index].end);
            }
        }
        let mut gaps = 0;
        for row in rows.iter_mut().skip(1) {
            if self.entries[row.entry].depth == 0 {
                gaps += gap;
            }
            row.gaps = gaps;
        }
        self.rows = rows;
    }

    fn row_height(cx: &App) -> f32 {
        cx.theme().space.row
    }

    /// Top of visible row `index` at the theme's row height.
    fn top(&self, index: usize, row_height: f32) -> f32 {
        PAD + row_height * index as f32 + GAP * self.rows[index].gaps as f32
    }

    fn disabled(&self, index: usize) -> bool {
        self.entries[self.rows[index].entry].node.disabled
    }

    fn index_of(&self, id: &SharedString) -> Option<usize> {
        self.rows.iter().position(|row| self.entries[row.entry].node.id == *id)
    }

    /// The keyboard's row: the selection if visible and enabled, else the first enabled row.
    fn current(&self) -> Option<usize> {
        self.selected
            .as_ref()
            .and_then(|id| self.index_of(id))
            .filter(|&i| !self.disabled(i))
            .or_else(|| (0..self.rows.len()).find(|&i| !self.disabled(i)))
    }

    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.entries[self.rows[index].entry].node.id.clone();
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id.clone());
            cx.emit(TreeEvent::Select(id.clone()));
            if let Some(listener) = self.on_select.clone() {
                listener(&id, window, cx);
            }
        }
        cx.notify();
    }

    /// Selection follows focus: select, reveal and glide to the row.
    fn move_to(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select(index, window, cx);
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        self.glide_to(Some(index), cx);
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.entries[self.rows[index].entry].node.id.clone();
        cx.emit(TreeEvent::Activate(id.clone()));
        if let Some(listener) = self.on_activate.clone() {
            listener(&id, window, cx);
        }
    }

    /// Opens or closes the node of visible row `index`; keeps the selection's row and reports the open ids.
    fn toggle(&mut self, index: usize, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let entry = self.rows[index].entry;
        let id = self.entries[entry].node.id.clone();
        let changed = if open { self.expanded.insert(id) } else { self.expanded.remove(&id) };
        if !changed {
            return;
        }
        self.rebuild();
        self.glide.set(None, None);
        let open_ids: Vec<SharedString> =
            self.entries.iter().filter(|e| self.expanded.contains(&e.node.id)).map(|e| e.node.id.clone()).collect();
        cx.emit(TreeEvent::Expand(open_ids.clone()));
        if let Some(listener) = self.on_expand.clone() {
            listener(&open_ids, window, cx);
        }
        cx.notify();
    }

    fn glide_to(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let row_height = Self::row_height(cx);
        let duration = (!motion::reduced(cx)).then(|| cx.theme().duration.d2);
        if self.glide.set(index.map(|i| (i, self.top(i, row_height))), duration) {
            cx.notify();
        }
    }

    fn type_char(&mut self, ch: char, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(cur) = self.current() else { return false };
        let now = Instant::now();
        if self.typed.1.is_none_or(|at| now.duration_since(at) > TYPEAHEAD) {
            self.typed.0.clear();
        }
        self.typed.0.extend(ch.to_lowercase());
        self.typed.1 = Some(now);
        // A repeated letter ("rr") cycles through rows starting with it, as the web comment intends (its code
        // searches for the prefix "rr" instead); a longer prefix searches from the current row.
        let first = self.typed.0.chars().next();
        let repeated = self.typed.0.chars().all(|c| Some(c) == first);
        let text: String = if repeated { self.typed.0.chars().take(1).collect() } else { self.typed.0.clone() };
        let enabled: Vec<usize> = (0..self.rows.len()).filter(|&i| !self.disabled(i)).collect();
        let at = enabled.iter().position(|&i| i == cur).unwrap_or(0);
        let from = (at + usize::from(repeated)).min(enabled.len());
        let hit = enabled[from..].iter().chain(&enabled[..from]).copied().find(|&i| {
            self.entries[self.rows[i].entry].node.label.to_lowercase().starts_with(&text)
        });
        match hit {
            Some(index) => {
                self.move_to(index, window, cx);
                true
            }
            None => false,
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
            return;
        }
        let Some(cur) = self.current() else { return };
        let key = keystroke.key.as_str();
        if let Some(to) = roving(key, Some(cur), self.rows.len(), |i| self.disabled(i)) {
            cx.stop_propagation();
            self.move_to(to, window, cx);
            return;
        }
        let row = self.rows[cur];
        let has_kids = !self.entries[row.entry].children.is_empty();
        let open = self.is_open(row.entry);
        match key {
            "right" => {
                cx.stop_propagation();
                if has_kids && !open {
                    self.toggle(cur, true, window, cx);
                } else if open && row.end > cur + 1 && !self.disabled(cur + 1) {
                    self.move_to(cur + 1, window, cx);
                }
            }
            "left" => {
                cx.stop_propagation();
                if open {
                    self.toggle(cur, false, window, cx);
                } else if let Some(parent) = row.parent {
                    self.move_to(parent, window, cx);
                }
            }
            "enter" => {
                cx.stop_propagation();
                self.select(cur, window, cx);
                self.activate(cur, window, cx);
            }
            "space" => {
                cx.stop_propagation();
                self.select(cur, window, cx);
            }
            _ => {
                let ch = keystroke.key_char.as_deref().and_then(|text| {
                    let mut chars = text.chars();
                    chars.next().filter(|ch| chars.next().is_none() && !ch.is_whitespace() && !ch.is_control())
                });
                if let Some(ch) = ch
                    && self.type_char(ch, window, cx)
                {
                    cx.stop_propagation();
                }
            }
        }
    }

    fn click(&mut self, index: usize, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled(index) {
            return;
        }
        window.focus(&self.focus, cx);
        self.select(index, window, cx);
        if event.click_count() >= 2 {
            let entry = self.rows[index].entry;
            if !self.entries[entry].children.is_empty() {
                let open = self.is_open(entry);
                self.toggle(index, !open, window, cx);
            }
            self.activate(index, window, cx);
        }
    }

    /// The highlight and guides for rows `range`, as absolute layers placed relative to row `range.start`.
    fn overlay(&self, range: Range<usize>, row_height: f32, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let origin = self.top(range.start, row_height);
        let mut layer = div().absolute().top_0().left_0().right_0();
        if let Some(top) = self.glide.top().0 {
            layer = layer.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(top - origin))
                    .h(px(row_height))
                    .child(surface(theme.depth.highlight.clone(), theme.radius.chip).height(row_height).w_full()),
            );
        }
        if self.indent_guides {
            // Open groups crossing the range: the ancestors of its first row, and groups opening inside it.
            let mut groups = Vec::new();
            let mut parent = self.rows[range.start].parent;
            while let Some(p) = parent {
                groups.push(p);
                parent = self.rows[p].parent;
            }
            groups.extend(range.clone().filter(|&i| self.rows[i].end > i + 1));
            let line = theme.color.line_soft;
            layer = layer.children(groups.into_iter().map(|g| {
                let row = self.rows[g];
                let depth = self.entries[row.entry].depth as f32;
                let top = self.top(g + 1, row_height);
                let bottom = self.top(row.end - 1, row_height) + row_height;
                div()
                    .absolute()
                    .left(px(INDENT_BASE + INDENT_STEP * depth + 8.))
                    .top(px(top - origin))
                    .w(px(1.))
                    .h(px(bottom - top))
                    .bg(line)
            }));
        }
        layer.into_any_element()
    }

    fn render_row(&self, index: usize, overlay: Option<AnyElement>, ring: bool, row_height: f32, cx: &mut Context<Self>) -> AnyElement {
        let row = self.rows[index];
        let entry = &self.entries[row.entry];
        let node = &entry.node;
        let theme = cx.theme();
        let c = &theme.color;
        let kids = !entry.children.is_empty();
        let open = self.is_open(row.entry);
        let selected = self.selected.as_ref() == Some(&node.id);
        let fg = match node.status {
            VcsStatus::None => c.fg,
            VcsStatus::Modified => c.vcs_modified,
            VcsStatus::Added => c.vcs_added,
            VcsStatus::Deleted => c.vcs_deleted,
            VcsStatus::Conflict => c.vcs_conflict,
            VcsStatus::Ignored => c.fg_subtle,
        };
        let radius = theme.radius.chip;
        let subtle = c.fg_subtle;
        let xs = theme.text.xs;
        let fill = if self.focused { c.selected } else { c.selected_inactive };
        let focus_ring = c.focus_ring;
        let disabled = node.disabled;

        let chevron = div().flex().flex_none().items_center().justify_center().size(sp(16.));
        let chevron = if kids {
            let toggle_id = node.id.clone();
            chevron
                .id("chevron")
                .debug_selector(|| format!("toggle-{toggle_id}"))
                .child(Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight }).size(sp(12.)).color(subtle))
                .when(!disabled, |this| {
                    this.on_click(cx.listener(move |tree, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        let entry = tree.rows[index].entry;
                        let open = tree.is_open(entry);
                        tree.toggle(index, !open, window, cx);
                    }))
                })
                .into_any_element()
        } else {
            chevron.into_any_element()
        };
        let icon = match node.icon {
            _ if node.no_icon => None,
            Some(icon) => Some(Icon::new(icon).size(sp(16.)).into_any_element()),
            None => Some(
                FileIcon::new(if open && node.kind == FileKind::Folder { FileKind::FolderOpen } else { node.kind })
                    .into_any_element(),
            ),
        };
        let label = if node.highlight.is_empty() {
            web_text(node.label.clone()).into_any_element()
        } else {
            Highlight::new(node.label.clone(), node.highlight.iter().cloned()).into_any_element()
        };
        let selector = node.id.clone();
        div()
            .id(node.id.clone())
            .debug_selector(|| format!("tree-{selector}"))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(sp(6.))
            .w_full()
            .h(px(row_height))
            .pl(sp(INDENT_BASE + INDENT_STEP * entry.depth as f32))
            .pr(sp(8.))
            .rounded(px(radius))
            .text_color(fg)
            .when(index > 0 && entry.depth == 0 && self.height.is_none(), |this| this.mt(sp(GAP)))
            .when(node.status == VcsStatus::Deleted, |this| this.line_through())
            .when(selected, |this| this.bg(fill))
            .when(disabled, |this| this.opacity(0.45).cursor_not_allowed())
            .when(!disabled, |this| {
                this.on_hover(cx.listener(move |tree, hovered: &bool, _, cx| {
                    if *hovered {
                        tree.glide_to(Some(index), cx);
                    }
                }))
                .on_click(cx.listener(move |tree, event: &ClickEvent, window, cx| tree.click(index, event, window, cx)))
            })
            .children(overlay)
            .child(chevron)
            .children(icon)
            .child(div().flex_1().min_w_0().truncate().child(label))
            .children(node.meta.clone().map(|meta| {
                div()
                    .flex_none()
                    .text_size(px(xs.size))
                    .line_height(px(xs.line_height))
                    .text_color(subtle)
                    .child(web_text(meta))
            }))
            .children(node.badge.clone().map(|badge| {
                div().flex_none().child(Badge::new(badge).size(BadgeSize::Sm).tone(Tone::Neutral))
            }))
            .when(ring, |this| this.child(interaction::focus_ring(radius, focus_ring)))
            .into_any_element()
    }

    fn render_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if range.is_empty() {
            return Vec::new();
        }
        let row_height = Self::row_height(cx);
        let ring = (self.focus.is_focused(window) && window.last_input_was_keyboard()).then(|| self.current()).flatten();
        let overlay = self.overlay(range.clone(), row_height, cx);
        let mut overlay = Some(overlay);
        range.map(|i| self.render_row(i, overlay.take(), ring == Some(i), row_height, cx)).collect()
    }
}

impl Focusable for Tree {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Tree {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, moving) = self.glide.top();
        if moving {
            window.request_animation_frame();
        } else {
            self.glide.settle();
        }
        let theme = cx.theme();
        let base = theme.text.base;
        let root = div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .font_family(theme.font.sans.clone())
            .text_size(px(base.size))
            .line_height(px(base.line_height))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_hover(cx.listener(|tree, hovered: &bool, _, cx| {
                if !*hovered {
                    tree.glide_to(None, cx);
                }
            }));
        match self.height {
            None => {
                let count = self.rows.len();
                let rows = self.render_range(0..count, window, cx);
                root.p(sp(PAD)).children(rows)
            }
            Some(height) => root.h(px(height)).child(
                uniform_list("tree-rows", self.rows.len(), cx.processor(Self::render_range))
                    .track_scroll(&self.scroll)
                    .size_full()
                    .p(sp(PAD)),
            ),
        }
    }
}
