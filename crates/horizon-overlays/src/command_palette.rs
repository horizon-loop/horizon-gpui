//! `CommandPalette` (web `overlays/CommandPalette.tsx`, GPUIX `overlays/CommandPalette.tsx`): a searchable tray of
//! files, symbols and actions with fuzzy matching ([`crate::fuzzy`]), result-type tabs and keyboard navigation.
//!
//! ```text
//!   tray (hz-tray rounded-hz-tray p-2, 560 px; modal: top 18vh, centred, scrim)
//!     search well (h-12 rounded-hz-card pl-4 pr-2 gap-3): search icon · input (text-lg) · ⌘K keycap (hotkey, modal)
//!     tabs (gap-1 px-1 pt-2): pills, the selected one raised (`depth.highlight`)
//!     results (max 420 px, virtualized `list()`): GROUP · count labels, 40px rows (icon · highlighted label · ↵ /
//!       shortcut / detail)
//!     empty state "No results for “q”"     footer "↵ open · esc close"
//! ```
//!
//! Behaviour (web): the input keeps focus; Up/Down move the raised highlight (wrapping) and keep it in view; Enter
//! selects the highlighted row and closes; Tab / Shift+Tab cycle the tabs (inline: Tab leaves after the last tab);
//! Escape closes (overlay host). The highlight resets to the first row when the query, tab or open state changes.
//! The query is kept when the palette closes. ⌘K / Ctrl+K toggles a modal palette while `hotkey` is on.
//!
//! Performance: one entity; the results are a `list()` that builds only the rows in view, so a few hundred items
//! cost the same per frame as twenty. Re-filtering per keystroke reuses the matcher's DP tables and the labels'
//! precomputed char data ([`crate::fuzzy::Target`]); highlight moves re-render the palette only.

use horizon_core::sp;
use crate::fuzzy::{Matcher, Target};
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement, IntoElement, KeystrokeEvent, ListAlignment, ListState, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div, list, prelude::FluentBuilder,
    px,
};
use gpui_base::input::{Input, InputEditorStyle, InputEvent, InputState, IndentInline, MoveDown, MoveUp, OutdentInline};
use horizon_core::components::text::web_text;
use horizon_core::infra::list::ListRowVariant;
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::motion;
use horizon_core::prelude::*;
use horizon_core::theme::ThemeName;
use smallvec::SmallVec;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

/// Web `w-[560px]`.
const WIDTH: f32 = 560.;
/// Web `max-h-[420px]` on the results.
const LIST_MAX: f32 = 420.;
/// Group label: `GROUP_LABEL px-3 pt-3` = 12 + 14 + 4.
const LABEL_HEIGHT: f32 = 30.;
/// Web `text-[14.5px]` on result rows.
const ROW_TEXT: f32 = 14.5;
const DEFAULT_FOOTER: &str = "↵ open · esc close";

type Select = Rc<dyn Fn(&mut Window, &mut App)>;

/// One palette entry.
#[derive(Clone)]
pub struct CommandItem {
    id: SharedString,
    label: SharedString,
    group: SharedString,
    kind: Option<FileKind>,
    icon: Option<IconName>,
    icon_tone: Option<Tone>,
    detail: Option<SharedString>,
    shortcut: SmallVec<[SharedString; 3]>,
    on_select: Option<Select>,
}

impl CommandItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        CommandItem {
            id: id.into(),
            label: label.into(),
            group: SharedString::default(),
            kind: None,
            icon: None,
            icon_tone: None,
            detail: None,
            shortcut: SmallVec::new(),
            on_select: None,
        }
    }

    /// Group heading the item lists under (and the tab that filters to it).
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = group.into();
        self
    }

    /// A file: its [`FileIcon`].
    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Icon colour other than `fg-muted` (Ask Apollo: `Tone::Ai`).
    pub fn icon_tone(mut self, tone: Tone) -> Self {
        self.icon_tone = Some(tone);
        self
    }

    /// Right-aligned mono-caps metadata.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Keycaps shown as mono text at the right, e.g. `["⌘", "D"]`.
    pub fn shortcut<S: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.shortcut = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Runs after the palette closed.
    pub fn on_select(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(listener));
        self
    }

    pub fn id(&self) -> &SharedString {
        &self.id
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }
}

/// The web `DEFAULT_ITEMS`: twenty neutral Files, Symbols and Actions.
pub fn default_command_items() -> Vec<CommandItem> {
    let file = |id: &str, label: &str, kind: FileKind, detail: &str| {
        CommandItem::new(SharedString::from(id.to_owned()), SharedString::from(label.to_owned()))
            .group("Files")
            .kind(kind)
            .detail(SharedString::from(detail.to_owned()))
    };
    let symbol = |id: &str, label: &str, icon: IconName, detail: &str| {
        CommandItem::new(SharedString::from(id.to_owned()), SharedString::from(label.to_owned()))
            .group("Symbols")
            .icon(icon)
            .detail(SharedString::from(detail.to_owned()))
    };
    let action = |id: &str, label: &str, icon: IconName| {
        CommandItem::new(SharedString::from(id.to_owned()), SharedString::from(label.to_owned())).group("Actions").icon(icon)
    };
    vec![
        file("f1", "InvoiceService.kt", FileKind::Kotlin, "billing"),
        file("f2", "RateTable.kt", FileKind::Kotlin, "billing"),
        file("f3", "ledger.ts", FileKind::Ts, "core"),
        file("f4", "schema.sql", FileKind::Sql, "db"),
        file("f5", "package.json", FileKind::Json, "root"),
        file("f6", "README.md", FileKind::Md, "root"),
        file("f7", "billing-rates", FileKind::Folder, "4 files"),
        symbol("s1", "InvoiceService", IconName::Box, "class"),
        symbol("s2", "computeRate", IconName::Hash, "function"),
        symbol("s3", "RateTable", IconName::Box, "class"),
        symbol("s4", "parseLedger", IconName::Hash, "function"),
        symbol("s5", "LedgerEntry", IconName::Type, "type"),
        symbol("s6", "DEFAULT_CURRENCY", IconName::Hash, "constant"),
        action("a1", "New file", IconName::Plus).shortcut(["⌘", "N"]),
        action("a2", "Open settings", IconName::Settings).shortcut(["⌘", ","]),
        action("a3", "Toggle sidebar", IconName::PanelLeft),
        action("a4", "Ask Apollo", IconName::Sparkles).icon_tone(Tone::Ai).shortcut(["⌘", "J"]),
        action("a5", "Duplicate", IconName::CopyPlus).shortcut(["⌘", "D"]),
        action("a6", "Pin to sidebar", IconName::Pin).shortcut(["⌥", "P"]),
        action("a7", "Export…", IconName::Share).shortcut(["⇧", "⌘", "E"]),
    ]
}

/// The web `DEFAULT_TABS`.
pub const DEFAULT_TABS: [&str; 4] = ["All", "Files", "Symbols", "Actions"];

/// What the palette reports to subscribers (`cx.subscribe`); the same moments as its `on_*` callbacks.
#[derive(Clone, Debug, PartialEq)]
pub enum CommandPaletteEvent {
    /// A row was chosen (Enter or click): the item id.
    Select(SharedString),
    QueryChange(SharedString),
    OpenChange(bool),
}

enum Entry {
    Label { group: SharedString, count: usize },
    Row { item: usize, ranges: SmallVec<[Range<usize>; 4]> },
}

/// See the module docs.
///
/// ```ignore
/// let palette = cx.new(|cx| {
///     CommandPalette::new("palette", window, cx)
///         .items(default_command_items())
///         .tabs(DEFAULT_TABS)
///         .placeholder("Search files, symbols and actions")
///         .on_select(|item, _, _| println!("{}", item.label()))
/// });
/// // render: .child(palette.clone())   (modal palettes render nothing in place)
/// // open:   palette.update(cx, |p, cx| p.open(window, cx))   or ⌘K
/// ```
pub struct CommandPalette {
    id: ElementId,
    items: Rc<[CommandItem]>,
    targets: Vec<Target>,
    tabs: Vec<SharedString>,
    tab: usize,
    input: Entity<InputState>,
    query: SharedString,
    pending_query: Option<SharedString>,
    placeholder: SharedString,
    applied_placeholder: Option<SharedString>,
    styled_for: Option<(ThemeName, bool)>,
    footer: Option<SharedString>,
    hotkey: bool,
    inline: bool,
    default_open: bool,
    matcher: Matcher,
    entries: Vec<Entry>,
    /// Entry index of each result row, in order (the highlight indexes this).
    rows: Vec<usize>,
    active: Option<usize>,
    list: ListState,
    overlay: Option<OverlayId>,
    /// Bumped on every open: keys the entry animation.
    opened: u64,
    /// Width of a result row (the tray's inner width): `list()` lays items out as roots, where `w_full` has nothing
    /// to resolve against.
    row_width: f32,
    /// Opening with motion builds the rows over the entry fade's first frames (opacity ~0.05, 0.13): no rows, then
    /// the top half, then all. Rows showing for the first time are shaped and their glyphs rasterized; spreading that
    /// keeps each opening frame in budget with nothing visibly changing. 2 = fully built (inline, reduced motion).
    rows_stage: u8,
    on_select: Option<Rc<dyn Fn(&CommandItem, &mut Window, &mut App)>>,
    on_query_change: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,
    on_open_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
    hotkey_subscription: Option<Subscription>,
    _input: Subscription,
}

impl EventEmitter<CommandPaletteEvent> for CommandPalette {}

impl CommandPalette {
    /// A modal palette (open it with [`CommandPalette::open`] or ⌘K); [`CommandPalette::inline`] renders it in
    /// place instead.
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        let mut palette = CommandPalette {
            id: id.into(),
            items: Rc::from([]),
            targets: Vec::new(),
            tabs: Vec::new(),
            tab: 0,
            input,
            query: SharedString::default(),
            pending_query: None,
            placeholder: SharedString::default(),
            applied_placeholder: None,
            styled_for: None,
            footer: Some(DEFAULT_FOOTER.into()),
            hotkey: true,
            inline: false,
            default_open: false,
            matcher: Matcher::default(),
            entries: Vec::new(),
            rows: Vec::new(),
            active: None,
            list: ListState::new(0, ListAlignment::Top, px(200.)),
            overlay: None,
            opened: 0,
            row_width: WIDTH - 16.,
            rows_stage: 2,
            on_select: None,
            on_query_change: None,
            on_open_change: None,
            hotkey_subscription: None,
            _input: subscription,
        };
        palette.install_hotkey(window, cx);
        warm_symbol_fallback(window, cx);
        palette
    }

    pub fn items(mut self, items: impl Into<Rc<[CommandItem]>>) -> Self {
        self.set_items_inner(items.into());
        self
    }

    /// "All" (the first tab) shows everything; every other tab filters by group. Empty: no strip.
    pub fn tabs<S: Into<SharedString>>(mut self, tabs: impl IntoIterator<Item = S>) -> Self {
        self.tabs = tabs.into_iter().map(Into::into).collect();
        self.tab = 0;
        self.refilter();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The initial query (uncontrolled).
    pub fn default_query(mut self, query: impl Into<SharedString>) -> Self {
        let query = query.into();
        self.query = query.clone();
        self.pending_query = Some(query);
        self.refilter();
        self
    }

    /// Footer text; `None` omits it. Default "↵ open · esc close".
    pub fn footer(mut self, footer: Option<SharedString>) -> Self {
        self.footer = footer;
        self
    }

    /// ⌘K / Ctrl+K toggles the (modal) palette; shows the ⌘K keycap. Default true.
    pub fn hotkey(mut self, hotkey: bool) -> Self {
        self.hotkey = hotkey;
        if !hotkey {
            self.hotkey_subscription = None;
        }
        self
    }

    /// Render in place as a panel instead of a modal (previews, screenshots, embedded pickers).
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        if inline {
            self.hotkey_subscription = None;
        }
        self
    }

    /// Opens on the first render (modal).
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// A row was chosen (after the item's own `on_select`, after the palette closed).
    pub fn on_select(mut self, listener: impl Fn(&CommandItem, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(listener));
        self
    }

    pub fn on_query_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_query_change = Some(Rc::new(listener));
        self
    }

    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }

    pub fn set_items(&mut self, items: impl Into<Rc<[CommandItem]>>, cx: &mut Context<Self>) {
        self.set_items_inner(items.into());
        cx.notify();
    }

    fn set_items_inner(&mut self, items: Rc<[CommandItem]>) {
        self.targets = items.iter().map(|item| Target::new(&item.label)).collect();
        self.items = items;
        self.refilter();
    }

    /// The current query.
    pub fn query(&self) -> &SharedString {
        &self.query
    }

    /// Replaces the query (controlled use). Emits no change event.
    pub fn set_query(&mut self, query: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let query = query.into();
        self.pending_query = None;
        self.query = query.clone();
        self.input.update(cx, |input, cx| input.set_value(query, window, cx));
        self.refilter();
        cx.notify();
    }

    /// The selected tab's label.
    pub fn tab(&self) -> Option<&SharedString> {
        self.tabs.get(self.tab)
    }

    pub fn set_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.tabs.len() && index != self.tab {
            self.tab = index;
            self.refilter();
            cx.notify();
        }
    }

    /// The highlighted item's id.
    pub fn highlighted(&self) -> Option<&SharedString> {
        let entry = &self.entries[self.rows[self.active?]];
        match entry {
            Entry::Row { item, .. } => Some(&self.items[*item].id),
            Entry::Label { .. } => None,
        }
    }

    /// Result ids in display order.
    pub fn results(&self) -> impl Iterator<Item = &SharedString> + '_ {
        self.rows.iter().filter_map(|&entry| match &self.entries[entry] {
            Entry::Row { item, .. } => Some(&self.items[*item].id),
            Entry::Label { .. } => None,
        })
    }

    /// Group headings in display order, with their row counts.
    pub fn groups(&self) -> impl Iterator<Item = (&SharedString, usize)> + '_ {
        self.entries.iter().filter_map(|entry| match entry {
            Entry::Label { group, count } => Some((group, *count)),
            Entry::Row { .. } => None,
        })
    }

    pub fn is_open(&self, window: &Window, cx: &App) -> bool {
        self.overlay.is_some_and(|id| overlay::is_open(id, window, cx))
    }

    /// The search input's focus handle.
    pub fn input_focus(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }

    /// Opens the modal palette (no-op inline or when open). Focus moves to the input and returns on close.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inline || self.is_open(window, cx) {
            return;
        }
        let this = cx.entity().downgrade();
        let palette = cx.entity();
        let layer_view = cx.new(|cx| PaletteLayer::new(palette, cx));
        let layer = Overlay::modal(layer_view)
            .modal_placement(ModalPlacement::TopOffset(0.18))
            .focus(&self.input_focus(cx))
            .on_close(move |_, window, cx| {
                // The palette may be the one closing it (Enter, a click, the hotkey): settle after this effect.
                let this = this.clone();
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |palette, cx| {
                        palette.overlay = None;
                        cx.notify();
                        if let Some(listener) = palette.on_open_change.clone() {
                            listener(false, window, cx);
                        }
                        cx.emit(CommandPaletteEvent::OpenChange(false));
                    });
                });
            });
        self.overlay = overlay::open(layer, window, cx);
        if self.overlay.is_some() {
            self.opened += 1;
            self.rows_stage = if motion::reduced(cx) { 2 } else { 0 };
            self.reset_highlight();
            // Web (Radix dialog autofocus, `select: true`): the input opens focused with the kept query selected, so
            // typing replaces it.
            if let Some(value) = self.pending_query.take() {
                self.input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
            self.input.update(cx, |input, cx| input.select_all(window, cx));
            cx.notify();
            if let Some(listener) = self.on_open_change.clone() {
                listener(true, window, cx);
            }
            cx.emit(CommandPaletteEvent::OpenChange(true));
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.overlay {
            overlay::close(id, window, cx);
        }
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open(window, cx) {
            self.close(window, cx);
        } else {
            self.open(window, cx);
        }
    }

    fn install_hotkey(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let owner = window.window_handle();
        self.hotkey_subscription = Some(cx.observe_keystrokes(move |palette, event: &KeystrokeEvent, window, cx| {
            let keystroke = &event.keystroke;
            let modifiers = keystroke.modifiers;
            if window.window_handle() != owner
                || keystroke.key != "k"
                || !(modifiers.platform || modifiers.control)
                || modifiers.alt
                || modifiers.shift
                || !palette.hotkey
                || palette.inline
            {
                return;
            }
            palette.toggle(window, cx);
        }));
    }

    /// Re-runs the filter for the current query and tab, regroups, resets the highlight and the list.
    fn refilter(&mut self) {
        let tab_filter = (self.tab > 0).then(|| self.tabs.get(self.tab).cloned()).flatten();
        self.matcher.set_query(&self.query);
        let mut scored: Vec<(usize, f32, SmallVec<[Range<usize>; 4]>)> = Vec::new();
        let mut groups: SmallVec<[SharedString; 8]> = SmallVec::new();
        for (index, item) in self.items.iter().enumerate() {
            if tab_filter.as_ref().is_some_and(|tab| *tab != item.group) {
                continue;
            }
            if !groups.contains(&item.group) {
                groups.push(item.group.clone());
            }
            if let Some(found) = self.matcher.score(&self.targets[index]) {
                scored.push((index, found.score, found.ranges.into_iter().collect()));
            }
        }
        if !self.matcher.query_is_empty() {
            scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        }
        self.entries.clear();
        self.rows.clear();
        for group in groups {
            let count = scored.iter().filter(|(item, ..)| self.items[*item].group == group).count();
            if count == 0 {
                continue;
            }
            if !group.is_empty() {
                self.entries.push(Entry::Label { group: group.clone(), count });
            }
            for (item, _, ranges) in scored.iter().filter(|(item, ..)| self.items[*item].group == group) {
                self.rows.push(self.entries.len());
                self.entries.push(Entry::Row { item: *item, ranges: ranges.clone() });
            }
        }
        self.list.reset(self.entries.len());
        self.reset_highlight();
    }

    fn reset_highlight(&mut self) {
        self.active = (!self.rows.is_empty()).then_some(0);
        self.list.scroll_to(gpui::ListOffset { item_ix: 0, offset_in_item: px(0.) });
    }

    fn set_active(&mut self, row: usize, reveal: bool, cx: &mut Context<Self>) {
        if self.active == Some(row) {
            return;
        }
        self.active = Some(row);
        if reveal {
            let entry = self.rows[row];
            // The first row of a group reveals its label too.
            let first = if entry > 0 && matches!(self.entries[entry - 1], Entry::Label { .. }) { entry - 1 } else { entry };
            self.list.scroll_to_reveal_item(first);
            self.list.scroll_to_reveal_item(entry);
        }
        cx.notify();
    }

    fn move_by(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.rows.len();
        if count == 0 {
            return;
        }
        let next = match self.active {
            None => 0,
            Some(at) => (at as isize + delta).rem_euclid(count as isize) as usize,
        };
        self.set_active(next, true, cx);
    }

    fn cycle_tab(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.tabs.len();
        if count < 2 {
            return;
        }
        self.tab = (self.tab as isize + delta).rem_euclid(count as isize) as usize;
        self.refilter();
        cx.notify();
    }

    fn select_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Entry::Row { item, .. }) = self.rows.get(row).map(|&entry| &self.entries[entry]) else { return };
        let item = self.items[*item].clone();
        self.close(window, cx);
        if let Some(listener) = item.on_select.clone() {
            listener(window, cx);
        }
        if let Some(listener) = self.on_select.clone() {
            listener(&item, window, cx);
        }
        cx.emit(CommandPaletteEvent::Select(item.id.clone()));
    }

    fn on_input_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                // Tabs never enter the query (web strips them).
                let value = self.input.read(cx).value();
                if value == self.query {
                    return;
                }
                self.query = value.clone();
                self.refilter();
                cx.notify();
                if let Some(listener) = self.on_query_change.clone() {
                    listener(&value, window, cx);
                }
                cx.emit(CommandPaletteEvent::QueryChange(value));
            }
            InputEvent::PressEnter { .. } => {
                if let Some(row) = self.active {
                    self.select_row(row, window, cx);
                }
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
        }
    }

    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(value) = self.pending_query.take() {
            self.input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let theme = cx.theme();
        let key = (theme.name, theme.glass);
        if self.styled_for != Some(key) {
            let style = InputEditorStyle {
                foreground: theme.color.fg,
                muted_foreground: theme.color.fg_subtle,
                selection: theme.color.selection_text,
                caret: theme.color.fg,
                ..InputEditorStyle::default()
            };
            self.styled_for = Some(key);
            self.input.update(cx, |input, _| input.set_editor_style(style));
        }
        if self.applied_placeholder.as_ref() != Some(&self.placeholder) {
            let placeholder = self.placeholder.clone();
            self.applied_placeholder = Some(placeholder.clone());
            self.input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        }
    }

    fn render_entry(&mut self, index: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (subtle, muted) = (theme.color.fg_subtle, theme.color.fg_muted);
        match &self.entries[index] {
            Entry::Label { group, count } => div()
                .w(px(self.row_width))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .h(px(LABEL_HEIGHT))
                .px(sp(12.))
                .pt(sp(12.))
                .pb(sp(4.))
                .child(Text::new(group.clone()).size(TextSize::Xs).caps().color(subtle))
                .child(Text::new(SharedString::from(count.to_string())).size(TextSize::Xs).caps().color(subtle))
                .into_any_element(),
            Entry::Row { item, ranges } => {
                let row = self.rows.partition_point(|&entry| entry < index);
                let active = self.active == Some(row);
                let item = &self.items[*item];
                let icon_color = item.icon_tone.map_or(muted, |tone| tone.colors(theme).hue);
                let icon: Option<AnyElement> = match (item.icon, item.kind) {
                    (Some(icon), _) => Some(Icon::new(icon).size(sp(16.)).color(icon_color).into_any_element()),
                    (None, Some(kind)) => Some(FileIcon::new(kind).into_any_element()),
                    (None, None) => None,
                };
                let trailing: Option<AnyElement> = if active {
                    Some(Kbd::new(["↵"]).size(KbdSize::Md).into_any_element())
                } else if !item.shortcut.is_empty() {
                    let keys: String = item.shortcut.iter().map(|key| key.as_ref()).collect();
                    Some(div().flex_none().child(Text::new(keys).size(TextSize::Sm).mono().color(subtle)).into_any_element())
                } else {
                    item.detail.clone().map(|detail| {
                        div().flex_none().child(Text::new(detail).size(TextSize::Xs).caps().color(subtle)).into_any_element()
                    })
                };
                let this = cx.entity().downgrade();
                let (hover, click) = (this.clone(), this);
                // `list()` lays items out at its width but does not stretch them: the column wrapper does.
                let element = ListRow::new((ElementId::from("hz-palette-row"), item.id.clone()))
                    .variant(ListRowVariant::Palette)
                    .highlighted(active)
                    .on_hover(move |_, cx| {
                        let _ = hover.update(cx, |palette, cx| palette.set_active(row, false, cx));
                    })
                    .on_click(move |_, window, cx| {
                        let _ = click.update(cx, |palette, cx| palette.select_row(row, window, cx));
                    })
                    .children(icon.map(|icon| div().flex().flex_none().items_center().justify_center().w(sp(16.)).child(icon)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(ROW_TEXT))
                            .child(Highlight::new(item.label.clone(), ranges.iter().cloned())),
                    )
                    .children(trailing);
                div().w(px(self.row_width)).flex().flex_col().child(element).into_any_element()
            }
        }
    }

    fn list_height(&self, cx: &App) -> f32 {
        let row = ListRowVariant::Palette.height(cx);
        let total: f32 = self
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Label { .. } => LABEL_HEIGHT,
                Entry::Row { .. } => row,
            })
            .sum();
        total.min(LIST_MAX)
    }

    fn render_tray(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        self.sync_editor(window, cx);
        let focused = self.input_focus(cx).is_focused(window);
        let list_height = self.list_height(cx);
        // Tray: 560px (modal: at most the viewport less 32px), `p-2`.
        let tray_width = if self.inline { WIDTH } else { WIDTH.min(f32::from(window.viewport_size().width) - 32.) };
        self.row_width = tray_width - 16.;
        let theme = cx.theme();
        let (fg, muted, subtle) = (theme.color.fg, theme.color.fg_muted, theme.color.fg_subtle);
        let lg = theme.text.lg;
        let base = theme.text.base;
        let highlight = theme.depth.highlight.clone();
        let hover_2 = theme.color.hover_2;
        let card_radius = theme.radius.card;
        // Floating (modal) palettes are panels: glass with panel glass on. The inline one lies in the page.
        let tray_depth = if self.inline { theme.depth.tray.clone() } else { theme.panels.tray.clone() };
        let tray_radius = theme.radius.tray;
        let show_hotkey = self.hotkey && !self.inline;
        let input_focus = self.input_focus(cx);

        // Web `hz-field h-12 rounded-hz-card pl-4 pr-2 gap-3`.
        let well = Well::new((self.id.clone(), "hz-palette-well"))
            .height(Some(48.))
            .radius(card_radius)
            .focused(focused)
            .on_press(move |window, cx| input_focus.focus(window, cx))
            .pl(sp(16.))
            .pr(sp(8.))
            .gap(sp(12.))
            .child(Icon::new(IconName::Search).size(sp(17.)).color(subtle))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h(px(lg.line_height))
                    .text_size(px(lg.size))
                    .line_height(px(lg.line_height))
                    .child(Input::new(&self.input)),
            )
            .when(show_hotkey, |this| this.child(Kbd::new(["⌘K"]).size(KbdSize::Md)));

        let entity = cx.entity().downgrade();
        let tabs = (!self.tabs.is_empty()).then(|| {
            div().flex().flex_row().gap(sp(4.)).px(sp(4.)).pt(sp(8.)).children(self.tabs.iter().enumerate().map(|(index, label)| {
                let selected = index == self.tab;
                let entity = entity.clone();
                let pill = div()
                    .id(("hz-palette-tab", index))
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(sp(28.))
                    .px(sp(12.))
                    .rounded(px(14.))
                    .text_size(px(base.size))
                    .line_height(px(base.line_height))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let _ = entity.update(cx, |palette, cx| palette.set_tab(index, cx));
                    })
                    .child(web_text(label.clone()));
                if selected {
                    Surface::on(pill, highlight.clone(), 14.).height(28.).text_color(fg).into_any_element()
                } else {
                    pill.text_color(muted).hover(move |style| style.text_color(fg)).into_any_element()
                }
            }))
        });

        // Opening build stages (see `rows_stage`): 0 = no rows, 1 = the rows filling the top half, 2 = all.
        let stage = self.rows_stage;
        if stage < 2 {
            self.rows_stage += 1;
            let this = cx.entity().downgrade();
            window.on_next_frame(move |_, cx| {
                let _ = this.update(cx, |_, cx| cx.notify());
            });
        }
        let results = (!self.entries.is_empty()).then(|| {
            if stage == 0 {
                return div().h(px(list_height)).into_any_element();
            }
            let shown = if stage == 1 { list_height / 2. } else { list_height };
            let list_state = self.list.clone();
            div()
                .h(px(list_height))
                .child(
                    ScrollArea::virtualized((self.id.clone(), "hz-palette-results"), list_state.clone())
                        .h(px(shown))
                        .child(list(list_state, cx.processor(Self::render_entry)).size_full()),
                )
                .into_any_element()
        });

        let empty = self.rows.is_empty().then(|| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(sp(8.))
                .px(sp(16.))
                .py(sp(24.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(sp(40.))
                        .rounded(px(card_radius))
                        .bg(hover_2)
                        .child(Icon::new(IconName::Search).size(sp(20.)).color(muted)),
                )
                .child(
                    Text::new(SharedString::from(format!("No results for “{}”", self.query)))
                        .size(TextSize::Md)
                        .weight(gpui::FontWeight::SEMIBOLD)
                        .color(fg),
                )
        });

        let footer = self.footer.clone().map(|footer| {
            div().px(sp(12.)).pt(sp(8.)).pb(sp(4.)).child(Text::new(footer).size(TextSize::Sm).color(subtle))
        });

        Surface::on(div().id((self.id.clone(), "hz-palette")).debug_selector(|| "hz-palette".into()), tray_depth, tray_radius)
            .panel(!self.inline)
            .flex()
            .flex_col()
            .p(sp(8.))
            .text_color(fg)
            .child(well)
            .children(tabs)
            .children(results)
            .children(empty)
            .children(footer)
    }
}

/// Loads the font faces the palette draws (sans regular / medium / semibold, mono regular / medium) and the symbol
/// fallbacks it needs (`↵`, `⌘`, curly quotes). Resolving a face the window has not used yet makes CoreText load it
/// and build its fallback cascade (measured: most of an 8-12 ms first-open frame, `MacTextSystem::font_id` →
/// `apply_features_and_fallbacks`, then `layout_line`). Shaping one line per face when the palette is created moves
/// that out of the frame that opens it; the platform keeps resolved faces for the app's lifetime.
fn warm_symbol_fallback(window: &mut Window, cx: &App) {
    use gpui::FontWeight;
    let theme = cx.theme();
    let size = px(theme.text.md.size);
    let text = SharedString::from("Ab ↵ ⌘⇧⌥ ·“”");
    let faces = [
        (theme.font.sans.clone(), FontWeight::NORMAL),
        (theme.font.sans.clone(), FontWeight::MEDIUM),
        (theme.font.sans.clone(), FontWeight::SEMIBOLD),
        (theme.font.mono.clone(), FontWeight::NORMAL),
        (theme.font.mono.clone(), FontWeight::MEDIUM),
    ];
    for (family, weight) in faces {
        let run = gpui::TextRun {
            len: text.len(),
            font: gpui::Font { weight, ..gpui::font(family) },
            color: theme.color.fg,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(text.clone(), size, &[run], None);
    }
}

impl Focusable for CommandPalette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input_focus(cx)
    }
}

impl Render for CommandPalette {
    /// Inline: the tray. Modal: nothing in place (the overlay host renders it through [`PaletteLayer`]).
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.default_open && !self.inline {
            self.default_open = false;
            let this = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let _ = this.update(cx, |palette, cx| palette.open(window, cx));
            });
        }
        if !self.inline {
            return div().into_any_element();
        }
        let tray = self.render_tray(window, cx);
        div()
            .key_context("HzPalette")
            .capture_action(cx.listener(Self::on_move_up))
            .capture_action(cx.listener(Self::on_move_down))
            .capture_action(cx.listener(Self::on_tab_inline))
            .capture_action(cx.listener(Self::on_shift_tab_inline))
            .w(px(WIDTH))
            .max_w_full()
            .child(tray)
            .into_any_element()
    }
}

impl CommandPalette {
    /// The tray at 560px (or the viewport less 32px); the overlay host places it 18vh down, centred, and closes it on
    /// a press outside it.
    fn render_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let viewport = window.viewport_size();
        let reduced = motion::reduced(cx);
        let d2 = cx.theme().duration.d2;
        let tray = self.render_tray(window, cx);
        let panel = div()
            .id("hz-palette-panel")
            .relative()
            .w(px(WIDTH).min(viewport.width - px(32.)))
            .key_context("HzPalette")
            .capture_action(cx.listener(Self::on_move_up))
            .capture_action(cx.listener(Self::on_move_down))
            .capture_action(cx.listener(Self::on_tab_modal))
            .capture_action(cx.listener(Self::on_shift_tab_modal))
            .child(tray);
        if reduced {
            return panel.into_any_element();
        }
        let ease = |t: f32| 1. - (1. - t).powi(3);
        panel
            .with_animation(
                ("hz-palette-enter", self.opened as usize),
                Animation::new(Duration::from_secs_f32(d2)).with_easing(ease),
                |this, t| this.opacity(t).top(px(-6. * (1. - t))),
            )
            .into_any_element()
    }
}

/// The modal palette's overlay content: renders the palette's modal panel and re-renders whenever the palette
/// notifies (the palette itself renders nothing in place when modal).
struct PaletteLayer {
    palette: Entity<CommandPalette>,
    _observe: Subscription,
}

impl PaletteLayer {
    fn new(palette: Entity<CommandPalette>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&palette, |_, _, cx| cx.notify());
        PaletteLayer { palette, _observe: observe }
    }
}

impl Render for PaletteLayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.palette.update(cx, |palette, cx| palette.render_modal(window, cx))
    }
}

impl CommandPalette {
    fn on_move_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(-1, cx);
        cx.stop_propagation();
    }

    fn on_move_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_by(1, cx);
        cx.stop_propagation();
    }

    fn on_tab_modal(&mut self, _: &IndentInline, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() >= 2 {
            self.cycle_tab(1, cx);
            cx.stop_propagation();
        }
    }

    fn on_shift_tab_modal(&mut self, _: &OutdentInline, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() >= 2 {
            self.cycle_tab(-1, cx);
            cx.stop_propagation();
        }
    }

    /// Inline, Tab leaves after the last tab (and Shift+Tab before the first): never trap Tab.
    fn on_tab_inline(&mut self, _: &IndentInline, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() >= 2 && self.tab + 1 < self.tabs.len() {
            self.cycle_tab(1, cx);
            cx.stop_propagation();
        }
    }

    fn on_shift_tab_inline(&mut self, _: &OutdentInline, _: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() >= 2 && self.tab > 0 {
            self.cycle_tab(-1, cx);
            cx.stop_propagation();
        }
    }
}
