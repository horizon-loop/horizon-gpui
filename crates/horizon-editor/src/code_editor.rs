//! `CodeEditor` (web `shell/CodeEditor.tsx`; GPUIX `shell/CodeEditor.tsx`): a read-only code surface with a gutter
//! (breakpoints, line numbers, VCS markers), a caret row with a blinking caret, diff lines, ghost suggestions, indent
//! guides, inline hints and an optional [`Minimap`].
//!
//! Web look: root `flex bg-hz-surface font-hz-mono text-hz-fg`, font sizes 12 / 13 / 14 with line heights 20 / 21 /
//! 22; the scroller `overflow-auto py-2.5`; gutter columns `16px 34px 3px` (a 16px breakpoint button with a 9px dot,
//! `bg-hz-danger ring-2 ring-hz-danger/20` when on, `danger/30` on hover; the line number `pr-3 text-right text-hz-xs
//! fg-subtle tabular`; a 3px `rounded-hz-chip` VCS marker); code cells `pl-3.5 pr-4 [tab-size:4]`. Row fills:
//! `success-tint` / `danger-tint` for diff lines, else `caret-row`, else `selected`. Diff signs (`+` / `−`) sit 2px
//! into the code cell. Comments are italic. Indent guides are `hz-hairline-l` per 4 leading spaces. The caret is a
//! `2px × 1.15em` bar (`ml-px`, text-bottom aligned, `hz-animate-caret`). Ghost text is italic `fg-subtle`, followed
//! by a `Tab to accept` keycap chip (`h-5 px-2 text-hz-xs font-medium fg-muted bg-hz-key shadow-hz-key rounded-full`,
//! `ml-2.5`). Inline hints sit `ml-6` after the text in `font-hz-sans text-hz-sm` (wrapped: right-aligned on a
//! reserved line under the text).
//!
//! **Performance.** Unwrapped rows are a `uniform_list` (every row is one line tall), so a 10,000-line file builds
//! only the rows in view and shapes only their text; scrolling notifies only this view. Each row is a handful of
//! elements: the gutter, one text with a run per span (from `horizon-text`'s highlighter, computed once per content,
//! never per frame; unwrapped a `horizon_text::CodeText`, whose shaping is kept app-wide, so scrolling back or
//! reopening the file does not shape a line again) and the decorations the line actually has. Indent guides and the
//! focus ring are painted by one list decoration (a canvas) for the visible range, not an element per guide. The
//! widest line is found once per content (character cells, tabs expanded), and only that row is measured for the
//! horizontal extent. Wrapped rows vary in height and use a `list()`. The caret blinks in its own cached view, by
//! timer (two frames per second), only while the editor is focused; unfocused it rests visible, so an idle editor
//! draws 0 frames (the web blinks always).
//!
//! **Editing hooks.** [`CodeEditor::code`] / [`CodeEditor::set_code`] keep a [`Highlighter`];
//! [`CodeEditor::splice_lines`] re-highlights from the edit until the tokenizer state converges (one line for an
//! in-line edit) and touches only those rows; the minimap re-rasterizes its tiles once per revision.
//!
//! Keys: the gutter is one tab stop (Up/Down/Home/End move between line buttons, Enter/Space toggles the
//! breakpoint); the code is a focusable read-only textbox (Up/Down/PageUp/PageDown/Home/End scroll). Breakpoints are
//! controlled ([`CodeEditor::breakpoints`] + [`CodeEditor::set_breakpoints`]) or uncontrolled
//! ([`CodeEditor::default_breakpoints`]); every toggle calls `on_toggle_breakpoint` and emits [`CodeEditorEvent`].

use horizon_core::sp;
use crate::blink::{CaretLook, caret};
use crate::line::{CodeLine, VcsMarker, expand_tabs, visual_width};
use crate::minimap::Minimap;
use gpui::{
    AnyElement, App, BorderStyle, Bounds, ClickEvent, Context, Corners, ElementId, EntityId, EventEmitter, FocusHandle,
    Focusable, Font, FontStyle, FontWeight, Hsla, IntoElement, KeyDownEvent, ListAlignment, ListHorizontalSizingBehavior,
    ListOffset, ListState, ParentElement, Pixels, Point, Render, ScrollStrategy, SharedString,
    StyleRefinement, Styled, StyledText, TextRun, UniformListDecoration, UniformListScrollHandle, Window, canvas, div,
    fill, font, list, point, prelude::*, px, quad, size, transparent_black, uniform_list,
};
use horizon_core::components::text::{exact_line_with, web_text};
use horizon_core::depth::Depth;
use horizon_core::tokens::TextStep;
use horizon_core::{ActiveTheme, Colors, Surface, interaction};
use horizon_text::{CodeText, DiffKind, HighlightedLine, Highlighter, Language, SyntaxKind, diff_background, syntax_color};
use std::collections::{BTreeSet, HashMap};
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

/// Web `fontSize` (12 | 13 | 14).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditorFontSize {
    /// 12px, 20px lines.
    Sm,
    /// 13px, 21px lines (the default).
    #[default]
    Base,
    /// 14px, 22px lines.
    Md,
}

impl EditorFontSize {
    /// Font size and line height in px (web `SIZE` / `LEAD`).
    pub fn metrics(self) -> (f32, f32) {
        match self {
            EditorFontSize::Sm => (12., 20.),
            EditorFontSize::Base => (13., 21.),
            EditorFontSize::Md => (14., 22.),
        }
    }
}

/// Gutter columns (web `grid-cols-[16px_34px_3px_1fr]`).
const BP_W: f32 = 16.;
const NUM_W: f32 = 34.;
const MARK_W: f32 = 3.;
/// The gutter's width.
pub const GUTTER_W: f32 = BP_W + NUM_W + MARK_W;
/// Code cell `pl-3.5 pr-4`.
const CODE_PL: f32 = 14.;
const CODE_PR: f32 = 16.;
/// Scroller `py-2.5`.
const PAD_Y: f32 = 10.;
/// Web `INDENT`.
const INDENT: usize = 4;
/// JetBrains Mono ascent 1.02em + descent 0.3em: the content box the caret's `align-text-bottom` uses.
const MONO_CONTENT: f32 = 1.32;
/// JetBrains Mono advance: 600 / 1000 em (fallback when the font can't be resolved).
const MONO_ADVANCE: f32 = 0.6;
/// `Tab to accept` chip: `h-5`.
const CHIP_H: f32 = 20.;

/// A right-side inline element for one line (web `inlineHints[n]`), rendered while the line is visible.
pub type InlineHint = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Events for `cx.subscribe`, at the same moments as the callbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeEditorEvent {
    /// A breakpoint toggle on this displayed line number.
    ToggleBreakpoint(usize),
}

pub struct CodeEditor {
    id: ElementId,
    lines: Rc<Vec<CodeLine>>,
    highlighter: Option<Highlighter>,
    /// Bumped on every content change: the minimap's tile key.
    revision: u64,
    /// The widest line in character cells (tabs expanded, ghost text included) and its index.
    widest: Option<usize>,
    first_line: usize,
    caret_line: Option<usize>,
    selection: Option<RangeInclusive<usize>>,
    show_gutter: bool,
    show_minimap: bool,
    wrap: bool,
    font_size: EditorFontSize,
    breakpoints: BTreeSet<usize>,
    controlled_breakpoints: bool,
    on_toggle_breakpoint: Option<Rc<dyn Fn(usize, &mut Window, &mut App)>>,
    hints: HashMap<usize, InlineHint>,
    aria_label: SharedString,
    corner_radius: f32,
    /// The code textbox.
    focus: FocusHandle,
    /// The gutter's roving tab stop, tracked by the button of [`CodeEditor::gutter_stop`].
    gutter_focus: FocusHandle,
    gutter_line: Option<usize>,
    scroll: UniformListScrollHandle,
    wrapped: ListState,
}

impl EventEmitter<CodeEditorEvent> for CodeEditor {}

impl CodeEditor {
    pub fn new(id: impl Into<ElementId>, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        let gutter_focus = cx.focus_handle().tab_stop(true);
        CodeEditor {
            id: id.into(),
            lines: Rc::new(Vec::new()),
            highlighter: None,
            revision: 0,
            widest: None,
            first_line: 1,
            caret_line: None,
            selection: None,
            show_gutter: true,
            show_minimap: false,
            wrap: false,
            font_size: EditorFontSize::default(),
            breakpoints: BTreeSet::new(),
            controlled_breakpoints: false,
            on_toggle_breakpoint: None,
            hints: HashMap::new(),
            aria_label: "Code editor".into(),
            corner_radius: 0.,
            focus,
            gutter_focus,
            gutter_line: None,
            scroll: UniformListScrollHandle::new(),
            wrapped: ListState::new(0, ListAlignment::Top, px(400.)),
        }
    }

    // --- builders (props) ----------------------------------------------------------------------------------------

    /// Source text, highlighted as `language` and kept in a [`Highlighter`] for [`CodeEditor::splice_lines`].
    pub fn code(mut self, code: &str, language: Language) -> Self {
        self.replace_code(code, language);
        self
    }

    /// Pre-tokenized lines with decorations (web `lines`); [`CodeEditor::splice_lines`] then has no highlighter.
    pub fn lines(mut self, lines: impl Into<Vec<CodeLine>>) -> Self {
        self.replace_lines(lines.into());
        self
    }

    /// Number of the first line (default 1). Caret, selection, breakpoints and hints use displayed numbers.
    pub fn first_line(mut self, first_line: usize) -> Self {
        self.first_line = first_line;
        self
    }

    pub fn caret_line(mut self, line: usize) -> Self {
        self.caret_line = Some(line);
        self
    }

    /// Whole lines highlighted as selected (displayed numbers, inclusive).
    pub fn selection(mut self, lines: RangeInclusive<usize>) -> Self {
        self.selection = Some(lines);
        self
    }

    pub fn show_gutter(mut self, show: bool) -> Self {
        self.show_gutter = show;
        self
    }

    pub fn show_minimap(mut self, show: bool) -> Self {
        self.show_minimap = show;
        self
    }

    pub fn wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self.sync_wrapped();
        self
    }

    pub fn font_size(mut self, size: EditorFontSize) -> Self {
        self.font_size = size;
        self
    }

    /// Controlled breakpoints (displayed line numbers): toggles only call `on_toggle_breakpoint`; the owner updates
    /// them with [`CodeEditor::set_breakpoints`].
    pub fn breakpoints(mut self, lines: impl IntoIterator<Item = usize>) -> Self {
        self.breakpoints = lines.into_iter().collect();
        self.controlled_breakpoints = true;
        self
    }

    /// Initial breakpoints when uncontrolled: the gutter toggles them itself.
    pub fn default_breakpoints(mut self, lines: impl IntoIterator<Item = usize>) -> Self {
        self.breakpoints = lines.into_iter().collect();
        self.controlled_breakpoints = false;
        self
    }

    pub fn on_toggle_breakpoint(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle_breakpoint = Some(Rc::new(handler));
        self
    }

    /// Right-side inline content for displayed line `line` (an AI suggestion chip, an error lens).
    pub fn inline_hint<E: IntoElement>(
        mut self,
        line: usize,
        render: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.hints.insert(line, Rc::new(move |window, cx| render(window, cx).into_any_element()));
        self
    }

    /// Accessible name of the code textbox (default "Code editor").
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Rounds the editor's own background: GPUI clips children to rectangles, so inside a rounded container (the
    /// web `rounded-hz-tray overflow-hidden` panel) pass the container's radius.
    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = radius;
        self
    }

    // --- state ---------------------------------------------------------------------------------------------------

    /// The displayed lines (shared with the minimap).
    pub fn code_lines(&self) -> &Rc<Vec<CodeLine>> {
        &self.lines
    }

    /// The current breakpoints (displayed line numbers).
    pub fn current_breakpoints(&self) -> &BTreeSet<usize> {
        &self.breakpoints
    }

    /// Content revision: bumped by every content change.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The gutter's tab stop (the code textbox is [`Focusable::focus_handle`]).
    pub fn gutter_focus_handle(&self) -> &FocusHandle {
        &self.gutter_focus
    }

    pub fn set_code(&mut self, code: &str, language: Language, cx: &mut Context<Self>) {
        self.replace_code(code, language);
        cx.notify();
    }

    pub fn set_lines(&mut self, lines: Vec<CodeLine>, cx: &mut Context<Self>) {
        self.replace_lines(lines);
        cx.notify();
    }

    /// Replaces lines `range` (0-based) with `new_lines` (each without `\n`) and re-highlights from the edit until
    /// the tokenizer state converges. Returns the re-highlighted range (new numbering); every other row keeps its
    /// highlighted line (same `Arc`). Needs content set with `code` / `set_code`; without a highlighter it returns
    /// an empty range and changes nothing.
    pub fn splice_lines<'a>(
        &mut self,
        range: Range<usize>,
        new_lines: impl IntoIterator<Item = &'a str>,
        cx: &mut Context<Self>,
    ) -> Range<usize> {
        let Some(highlighter) = &mut self.highlighter else { return 0..0 };
        let texts: Vec<&str> = new_lines.into_iter().collect();
        let inserted = texts.len();
        let changed = highlighter.splice(range.clone(), texts);
        let fresh = highlighter.lines();
        let start = range.start;
        let lines = Rc::make_mut(&mut self.lines);
        lines.splice(range.clone(), fresh[start..start + inserted].iter().cloned().map(CodeLine::new));
        for ix in changed.clone().filter(|ix| *ix >= start + inserted) {
            lines[ix].line = fresh[ix].clone();
        }
        if self.wrap {
            self.wrapped.splice(range, inserted);
            self.wrapped.remeasure_items(changed.clone());
        }
        self.content_changed();
        cx.notify();
        changed
    }

    pub fn set_caret_line(&mut self, line: Option<usize>, cx: &mut Context<Self>) {
        if self.caret_line != line {
            self.caret_line = line;
            cx.notify();
        }
    }

    pub fn set_selection(&mut self, lines: Option<RangeInclusive<usize>>, cx: &mut Context<Self>) {
        self.selection = lines;
        cx.notify();
    }

    pub fn set_breakpoints(&mut self, lines: impl IntoIterator<Item = usize>, cx: &mut Context<Self>) {
        self.breakpoints = lines.into_iter().collect();
        cx.notify();
    }

    pub fn set_show_minimap(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_minimap = show;
        cx.notify();
    }

    /// Scrolls so displayed line `line` is in view.
    pub fn scroll_to_line(&mut self, line: usize, cx: &mut Context<Self>) {
        if self.lines.is_empty() {
            return;
        }
        let ix = line.saturating_sub(self.first_line).min(self.lines.len() - 1);
        if self.wrap {
            self.wrapped.scroll_to_reveal_item(ix);
        } else {
            self.scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// The first and last displayed line numbers in view. Unwrapped: from the scroll offset and the viewport height
    /// of the last frame (`None` before the first paint). Wrapped: the top line and the next 23 (an estimate).
    pub fn visible_lines(&self) -> Option<RangeInclusive<usize>> {
        let n = self.lines.len();
        if n == 0 {
            return None;
        }
        if self.wrap {
            let top = self.wrapped.logical_scroll_top().item_ix.min(n - 1);
            return Some(self.first_line + top..=self.first_line + (top + 23).min(n - 1));
        }
        let lh = self.font_size.metrics().1;
        let state = self.scroll.0.borrow();
        let height = state.last_item_size.map(|s| s.item.height / px(1.))?;
        let offset = -(state.base_handle.offset().y / px(1.));
        let first = (((offset - PAD_Y).max(0.) / lh) as usize).min(n - 1);
        let last = ((((offset + height - PAD_Y) / lh).ceil()) as usize).clamp(first + 1, n);
        Some(self.first_line + first..=self.first_line + last - 1)
    }

    fn replace_code(&mut self, code: &str, language: Language) {
        let highlighter = Highlighter::new(code, language);
        self.lines = Rc::new(highlighter.lines().iter().cloned().map(CodeLine::new).collect());
        self.highlighter = Some(highlighter);
        self.content_changed();
        self.sync_wrapped();
    }

    fn replace_lines(&mut self, lines: Vec<CodeLine>) {
        self.lines = Rc::new(lines);
        self.highlighter = None;
        self.content_changed();
        self.sync_wrapped();
    }

    fn content_changed(&mut self) {
        self.revision += 1;
        let cells = |l: &CodeLine| visual_width(&l.line.text) + l.ghost.as_ref().map_or(0, |g| visual_width(g));
        self.widest = self.lines.iter().enumerate().max_by_key(|(_, l)| cells(l)).map(|(ix, _)| ix);
    }

    fn sync_wrapped(&mut self) {
        if self.wrap {
            self.wrapped.reset(self.lines.len());
        }
    }

    // --- breakpoints / keys --------------------------------------------------------------------------------------

    fn toggle_breakpoint(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.controlled_breakpoints {
            if !self.breakpoints.remove(&line) {
                self.breakpoints.insert(line);
            }
            cx.notify();
        }
        if let Some(handler) = self.on_toggle_breakpoint.clone() {
            handler(line, window, cx);
        }
        cx.emit(CodeEditorEvent::ToggleBreakpoint(line));
    }

    /// The gutter's tab stop: the last focused line, else the caret line when shown, else the first line.
    fn gutter_stop(&self) -> usize {
        let n = self.lines.len();
        let shown = |line: &usize| *line >= self.first_line && *line < self.first_line + n;
        self.gutter_line.filter(shown).or(self.caret_line.filter(shown)).unwrap_or(self.first_line)
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() || self.lines.is_empty() {
            return;
        }
        if self.gutter_focus.is_focused(window) {
            self.on_gutter_key(event.keystroke.key.as_str(), window, cx);
        } else if self.focus.is_focused(window) {
            self.on_code_key(event.keystroke.key.as_str(), cx);
        }
    }

    fn on_gutter_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (first, last) = (self.first_line, self.first_line + self.lines.len() - 1);
        let stop = self.gutter_stop();
        let to = match key {
            "up" => stop.saturating_sub(1).max(first),
            "down" => (stop + 1).min(last),
            "home" => first,
            "end" => last,
            "enter" | "space" => {
                cx.stop_propagation();
                self.toggle_breakpoint(stop, window, cx);
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        self.gutter_line = Some(to);
        self.scroll_to_line(to, cx);
    }

    fn on_code_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let n = self.lines.len();
        if self.wrap {
            let top = self.wrapped.logical_scroll_top().item_ix;
            let to = match key {
                "up" => top.saturating_sub(1),
                "down" => (top + 1).min(n - 1),
                "pageup" => top.saturating_sub(10),
                "pagedown" => (top + 10).min(n - 1),
                "home" => 0,
                "end" => n - 1,
                _ => return,
            };
            cx.stop_propagation();
            self.wrapped.scroll_to(ListOffset { item_ix: to, offset_in_item: px(0.) });
            cx.notify();
            return;
        }
        let lh = px(self.font_size.metrics().1);
        {
            let state = self.scroll.0.borrow();
            let Some(size) = state.last_item_size else { return };
            let page = size.item.height - lh;
            let max = (size.contents.height - size.item.height).max(px(0.));
            let offset = state.base_handle.offset();
            let y = -offset.y;
            let next = match key {
                "up" => y - lh,
                "down" => y + lh,
                "pageup" => y - page,
                "pagedown" => y + page,
                "home" => px(0.),
                "end" => max,
                _ => return,
            };
            state.base_handle.set_offset(point(offset.x, -next.clamp(px(0.), max)));
        }
        cx.stop_propagation();
        cx.notify();
    }

    // --- rendering -----------------------------------------------------------------------------------------------

    fn look(&self, window: &mut Window, cx: &App) -> Look {
        let theme = cx.theme();
        let (size, line_height) = self.font_size.metrics();
        let regular = font(theme.font.mono.clone());
        let italic = Font { style: FontStyle::Italic, ..regular.clone() };
        let text_system = window.text_system();
        let ch = text_system
            .ch_advance(text_system.resolve_font(&regular), px(size))
            .map(|p| p / px(1.))
            .unwrap_or(size * MONO_ADVANCE);
        Look {
            size,
            line_height,
            ch,
            regular,
            italic,
            sans: theme.font.sans.clone(),
            xs: theme.text.xs.size,
            sm: theme.text.sm,
            chip: theme.radius.chip,
            c: theme.color,
            key: theme.depth.key.clone(),
        }
    }

    fn render_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let look = self.look(window, cx);
        let state = RowState::new(self, window);
        range.map(|ix| self.render_row(ix, &look, &state, window, cx)).collect()
    }

    fn render_row(&self, ix: usize, look: &Look, state: &RowState, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let code = &self.lines[ix];
        let n = self.first_line + ix;
        let c = &look.c;
        let lh = look.line_height;
        let wrap = self.wrap;
        let is_caret = self.caret_line == Some(n);
        let selected = self.selection.as_ref().is_some_and(|s| s.contains(&n));
        let row_fill = match code.line.diff {
            Some(kind) => Some(diff_background(kind, c)),
            None if is_caret => Some(c.caret_row),
            None if selected => Some(c.selected),
            None => None,
        };

        let mut row = div()
            .debug_selector(|| format!("line-{n}"))
            .relative()
            .flex()
            .flex_row()
            .items_start()
            .min_h(px(lh))
            .when_some(row_fill, Styled::bg);
        row = if wrap { row.w_full() } else { row.min_w_full() };
        if self.show_gutter {
            let marker = code.marker.map(|m| match m {
                VcsMarker::Added => c.vcs_added,
                VcsMarker::Modified => c.vcs_modified,
                VcsMarker::Deleted => c.vcs_deleted,
            });
            row = row
                .child(self.breakpoint_button(n, look, state, cx))
                .child(
                    div()
                        .flex_none()
                        .w(px(NUM_W))
                        .h(px(lh))
                        .pr(sp(12.))
                        .flex()
                        .items_center()
                        .justify_end()
                        .text_size(px(look.xs))
                        .line_height(px(lh))
                        .text_color(c.fg_subtle)
                        .child(web_text(SharedString::from(n.to_string()))),
                )
                .child(div().flex_none().w(px(MARK_W)).self_stretch().when_some(marker, |m, color| {
                    m.bg(color).rounded(px(look.chip))
                }));
        }

        // The code cell: [diff sign] text (+ ghost) [caret] [chip] [hint].
        let mut cell = div().relative().flex().pl(sp(CODE_PL)).pr(sp(CODE_PR));
        cell = if wrap { cell.flex_1().min_w_0().flex_col() } else { cell.flex_none().flex_row().items_start() };
        if let Some(kind) = code.line.diff {
            let (sign, color) = match kind {
                DiffKind::Added => ("+", c.success_fg),
                DiffKind::Removed => ("\u{2212}", c.danger_fg),
            };
            cell = cell.child(div().absolute().left(px(2.)).top_0().h(px(lh)).text_color(color).child(web_text(sign)));
        }
        let caret_el = is_caret.then(|| {
            let h = (look.size * 1.15).round();
            let top = ((lh + MONO_CONTENT * look.size) / 2. - look.size * 1.15).max(0.).round();
            caret(
                (self.id.clone(), "caret"),
                CaretLook::Fill(c.fg),
                1.,
                state.focused,
                // web: ml-px — keeps the caret off the preceding glyph
                StyleRefinement::default().w(px(2.)).h(px(h)).ml(sp(1.)).mt(sp(top)).flex_none(),
                window,
                cx,
            )
        });
        let text = code_text(&code.line, code.ghost.as_ref(), look, wrap);
        let chip = code.ghost.is_some().then(|| {
            let label =
                exact_line_with("Tab to accept".into(), look.xs, Some(look.sans.clone()), Some(FontWeight::MEDIUM), window);
            div().flex_none().flex().items_center().h(px(lh)).when(!wrap, |d| d.ml(sp(10.))).when(wrap, |d| d.mr(sp(10.))).child(
                Surface::on(
                    div().flex().items_center().h(px(CHIP_H)).px(sp(8.)).text_color(c.fg_muted).text_size(px(look.xs)),
                    look.key.clone(),
                    CHIP_H / 2.,
                )
                .height(CHIP_H)
                .child(label),
            )
        });
        let hint = self.hints.get(&n).map(|render| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .h(px(lh))
                .when(!wrap, |d| d.ml(sp(24.)))
                .font_family(look.sans.clone())
                .text_size(px(look.sm.size))
                .line_height(px(look.sm.size))
                .whitespace_nowrap()
                .child(render(window, cx))
        });

        if wrap {
            let reserve = chip.is_some() || hint.is_some();
            cell = cell
                // `-mr-[1ch]`: GPUI's wrapper counts the space before a break against the width, CSS hangs it; one
                // extra cell makes lines that fit on the web fit here (the cell's `pr-4` keeps glyphs inside).
                .child(
                    div().flex().flex_row().flex_wrap().items_start().min_w_0().mr(sp(-look.ch)).child(text).children(caret_el),
                )
                .when(reserve, |cell| {
                    cell.child(div().flex().flex_row().items_center().justify_end().h(px(lh)).children(chip).children(hint))
                });
        } else {
            cell = cell.child(text).children(caret_el).children(chip).children(hint);
        }
        row.child(cell).into_any_element()
    }

    fn breakpoint_button(&self, n: usize, look: &Look, state: &RowState, cx: &mut Context<Self>) -> AnyElement {
        let c = &look.c;
        let on = self.breakpoints.contains(&n);
        let ring = state.gutter_ring == Some(n);
        let danger = c.danger;
        let group = SharedString::from(format!("hz-bp-{n}"));
        let dot = div()
            .size(sp(9.))
            .rounded_full()
            .when(on, |d| d.bg(danger))
            .when(!on, |d| d.group_hover(group.clone(), move |s| s.bg(danger.opacity(0.3))));
        div()
            .id((self.id.clone(), SharedString::from(format!("bp-{n}"))))
            .debug_selector(|| format!("bp-{n}"))
            .group(group)
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .w(px(BP_W))
            .h(px(look.line_height))
            .rounded(px(look.chip))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.gutter_line = Some(n);
                window.focus(&this.gutter_focus, cx);
                this.toggle_breakpoint(n, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(sp(13.))
                    .rounded_full()
                    .when(on, |d| d.bg(danger.opacity(0.2)))
                    .child(dot),
            )
            .when(ring, |b| b.child(interaction::focus_ring(look.chip, c.focus_ring)))
            .into_any_element()
    }
}

/// Theme values a row needs, resolved once per frame.
struct Look {
    size: f32,
    line_height: f32,
    ch: f32,
    regular: Font,
    italic: Font,
    sans: SharedString,
    xs: f32,
    sm: TextStep,
    chip: f32,
    c: Colors,
    key: Depth,
}

/// Focus facts every row of a frame shares.
struct RowState {
    /// The code textbox is focused (the caret blinks).
    focused: bool,
    /// The gutter line showing a focus-visible ring.
    gutter_ring: Option<usize>,
}

impl RowState {
    fn new(editor: &CodeEditor, window: &Window) -> Self {
        let ring = editor.gutter_focus.is_focused(window) && window.last_input_was_keyboard();
        RowState { focused: editor.focus.is_focused(window), gutter_ring: ring.then(|| editor.gutter_stop()) }
    }
}

/// The line's text (and its ghost suggestion, italic `fg-subtle`) with a run per span, comments italic, tabs expanded
/// to spaces. Unwrapped it never wraps; wrapped it wraps at the cell's width.
fn code_text(line: &HighlightedLine, ghost: Option<&SharedString>, look: &Look, wrap: bool) -> AnyElement {
    let run = |len: usize, font: &Font, color: Hsla| TextRun {
        len,
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let kind_font = |kind: SyntaxKind| if kind == SyntaxKind::Comment { &look.italic } else { &look.regular };
    let (mut text, mut runs): (String, Vec<TextRun>) = match expand_tabs(&line.text) {
        None if ghost.is_none() => {
            if line.text.is_empty() {
                return div().flex_none().h(px(look.line_height)).into_any_element();
            }
            let runs = line.spans.iter().map(|s| run(s.len(), kind_font(s.kind), syntax_color(s.kind, &look.c))).collect();
            return text_box(SharedString::from(line.text.clone()), runs, wrap);
        }
        None => (
            line.text.to_string(),
            line.spans.iter().map(|s| run(s.len(), kind_font(s.kind), syntax_color(s.kind, &look.c))).collect(),
        ),
        Some((text, map)) => {
            let runs = line
                .spans
                .iter()
                .map(|s| {
                    let len = (map[s.end as usize] - map[s.start as usize]) as usize;
                    run(len, kind_font(s.kind), syntax_color(s.kind, &look.c))
                })
                .collect();
            (text, runs)
        }
    };
    if let Some(ghost) = ghost {
        let ghost = expand_tabs(ghost).map_or_else(|| ghost.to_string(), |(t, _)| t);
        runs.push(run(ghost.len(), &look.italic, look.c.fg_subtle));
        text.push_str(&ghost);
    }
    if text.is_empty() {
        return div().flex_none().h(px(look.line_height)).into_any_element();
    }
    text_box(SharedString::from(text), runs, wrap)
}

/// Wrapped: a `StyledText` that wraps at the cell's width. Unwrapped: a [`CodeText`], whose shaping is kept app-wide
/// (scrolling back to a line or reopening the file does not shape it again).
fn text_box(text: SharedString, runs: Vec<TextRun>, wrap: bool) -> AnyElement {
    if wrap {
        div().min_w_0().child(web_text(StyledText::new(text).with_runs(runs))).into_any_element()
    } else {
        div().flex_none().child(CodeText::new(text, runs)).into_any_element()
    }
}

/// Indent guides and the code focus ring for the rows in view: one canvas per frame (a list decoration), not an
/// element per guide. It also tells the editor when the viewport height differs from the one its last render used
/// (the minimap's viewport rect reads it).
struct Decorations {
    lines: Rc<Vec<CodeLine>>,
    code_x: f32,
    ch: f32,
    line_height: f32,
    guide: Hsla,
    /// Focus ring: colour, radius, left inset (the gutter width).
    ring: Option<(Hsla, f32, f32)>,
    /// `Some(height the last render used)` while a minimap needs it.
    track_viewport: Option<Option<Pixels>>,
    editor: EntityId,
}

impl UniformListDecoration for Decorations {
    fn compute(
        &self,
        visible: Range<usize>,
        bounds: Bounds<Pixels>,
        scroll_offset: Point<Pixels>,
        _item_height: Pixels,
        item_count: usize,
        _window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        if let Some(used) = self.track_viewport
            && used != Some(bounds.size.height)
        {
            cx.notify(self.editor);
        }
        let lines = self.lines.clone();
        let (code_x, ch, lh, guide, ring) = (self.code_x, self.ch, self.line_height, self.guide, self.ring);
        canvas(
            |_, _, _| (),
            move |b, (), window, _| {
                for ix in visible {
                    let Some(code) = lines.get(ix) else { continue };
                    let lead = match code.line.spans.first() {
                        Some(s) if s.kind == SyntaxKind::Plain => {
                            code.line.text[s.range()].bytes().take_while(|b| *b == b' ').count()
                        }
                        _ => 0,
                    };
                    let top = b.origin.y + px(ix as f32 * lh);
                    for g in 0..lead / INDENT {
                        let x = b.origin.x + px(code_x + (g * INDENT) as f32 * ch);
                        window.paint_quad(fill(Bounds::new(point(x, top), size(px(1.), px(lh))), guide));
                    }
                }
                if let Some((color, radius, gutter)) = ring {
                    let o = px(3.);
                    let left = b.origin.x + px(gutter) - o;
                    let right = b.origin.x - scroll_offset.x + b.size.width + o;
                    let top = b.origin.y - o;
                    let bottom = b.origin.y + px(item_count as f32 * lh) + o;
                    window.paint_quad(quad(
                        Bounds::from_corners(point(left, top), point(right, bottom)),
                        Corners::all(px(radius + 3.)),
                        transparent_black(),
                        px(2.),
                        color,
                        BorderStyle::Solid,
                    ));
                }
            },
        )
        .size_full()
        .into_any_element()
    }
}

impl Focusable for CodeEditor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CodeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.look(window, cx);
        let c = look.c;
        let count = self.lines.len();
        let gutter_w = if self.show_gutter { GUTTER_W } else { 0. };
        let code_ring =
            (self.focus.is_focused(window) && window.last_input_was_keyboard()).then_some((c.focus_ring, look.chip, gutter_w));

        let body = if self.wrap {
            div()
                .relative()
                .size_full()
                .child(
                    list(
                        self.wrapped.clone(),
                        cx.processor(move |this: &mut Self, ix: usize, window, cx| {
                            let look = this.look(window, cx);
                            let state = RowState::new(this, window);
                            let row = this.render_row(ix, &look, &state, window, cx);
                            // `py-2.5` around the rows.
                            let last = ix + 1 == this.lines.len();
                            div().when(ix == 0, |d| d.pt(sp(PAD_Y))).when(last, |d| d.pb(sp(PAD_Y))).child(row).into_any_element()
                        }),
                    )
                    .size_full(),
                )
                .when_some(code_ring, |d, (color, radius, gutter)| {
                    d.child(
                        div()
                            .absolute()
                            .top(px(PAD_Y - 3.))
                            .bottom(px(PAD_Y - 3.))
                            .left(px(gutter - 3.))
                            .right(px(-3.))
                            .rounded(px(radius + 3.))
                            .border(px(2.))
                            .border_color(color),
                    )
                })
                .into_any_element()
        } else {
            let used = self.scroll.0.borrow().last_item_size.map(|s| s.item.height);
            let decorations = Decorations {
                lines: self.lines.clone(),
                code_x: gutter_w + CODE_PL,
                ch: look.ch,
                line_height: look.line_height,
                guide: c.line,
                ring: code_ring,
                track_viewport: self.show_minimap.then_some(used),
                editor: cx.entity_id(),
            };
            uniform_list((self.id.clone(), "lines"), count, cx.processor(Self::render_range))
                .track_scroll(&self.scroll)
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .with_width_from_item(self.widest)
                .with_decoration(decorations)
                .size_full()
                .py(sp(PAD_Y))
                .into_any_element()
        };

        let minimap = self.show_minimap.then(|| {
            let fallback = self.first_line..=self.first_line + count.min(24).saturating_sub(1);
            let viewport = self.visible_lines().unwrap_or(fallback);
            let from = viewport.start() - self.first_line + 1;
            let to = viewport.end() - self.first_line + 1;
            let fraction = if self.wrap {
                count.checked_sub(1).filter(|n| *n > 0).map_or(0., |n| from.saturating_sub(1) as f32 / n as f32)
            } else {
                let state = self.scroll.0.borrow();
                state.last_item_size.map_or(0., |s| {
                    let max = (s.contents.height - s.item.height) / px(1.);
                    if max > 0. { (-(state.base_handle.offset().y / px(1.)) / max).clamp(0., 1.) } else { 0. }
                })
            };
            Minimap::new((self.id.clone(), "minimap"), self.lines.clone())
                .viewport(from..=to)
                .scroll_fraction(fraction)
                .revision(self.revision)
        });

        div()
            .id(self.id.clone())
            .size_full()
            .when(self.show_gutter, |root| root.track_focus(&self.gutter_focus))
            .on_key_down(cx.listener(Self::on_key))
            .flex()
            .flex_row()
            .min_h_0()
            .min_w_0()
            .bg(c.surface)
            .rounded(px(self.corner_radius))
            .font_family(look.regular.family.clone())
            .text_size(px(look.size))
            .line_height(px(look.line_height))
            .text_color(c.fg)
            .child(
                div()
                    .id((self.id.clone(), "code"))
                    // Contained scrolling: a page around the editor doesn't scroll with it.
                    .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .track_focus(&self.focus)
                    .aria_label(self.aria_label.clone())
                    .child(body),
            )
            .children(minimap)
    }
}
