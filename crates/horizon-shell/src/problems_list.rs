//! `ProblemsList` (web `shell/ProblemsList.tsx`; GPUIX `shell/ProblemsList.tsx`): diagnostics as a tree: a summary
//! header, then problems grouped under collapsible file rows, or a flat list.
//!
//! Web: `flex min-h-0 flex-col bg-hz-surface`; the summary (`h-hz-row px-3 text-hz-sm fg-muted hz-hairline-b`: "3
//! errors · 4 warnings"); the tree `min-h-0 flex-1 overflow-auto p-1.5`. Rows `h-hz-row rounded-hz-chip text-hz-base`.
//! File row `gap-1.5 pl-1.5 pr-2`: a 16px chevron slot (12px `fg-subtle`, turned when open), a 14px file icon, the name
//! (`font-medium fg`, truncating) and a `Counter` of its problems; an open group ends with `pb-1`. Problem row `gap-2`,
//! `pl-6` grouped / `pl-3` flat: the 14px severity icon in its tone hue (error danger, warning warning, info info, hint
//! `fg-subtle` help), the message (`fg`, truncating), then `ml-auto gap-2 pl-2`: the file (flat only, `text-hz-sm`), the
//! source (`text-hz-xs`) and `line:column` (`text-hz-sm`, tabular), all `fg-muted`; last a 26px slot with the quick
//! fix lightbulb (a small ghost icon button), shown while the row is hovered or focused. The hovered (else the
//! keyboard-current) row gets the raised `depth.highlight`.
//!
//! Keys (one tab stop): Up/Down/Home/End move; Right expands a file, or steps into its first problem, or moves to a
//! problem's lightbulb (Escape or Left come back; Enter/Space press it); Left collapses a file or steps up to it;
//! Enter/Space toggle a file or open a problem. Click: a file row toggles, a problem row opens.
//!
//! Rendering: the visible rows are a GPUI `list()` (only rows near the viewport are built; 1,000 problems cost what
//! their visible rows cost), rebuilt only when problems or collapsed files change. Not ported: the highlight's glide
//! between rows (it moves without motion) and the collapse height animation.

use horizon_core::sp;
use gpui::{
    AnyElement, App, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ListAlignment, ListState, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, list, prelude::*, px,
};
use horizon_core::components::{FileIcon, Icon, IconButton, IconName, file_kind_from_name};
use horizon_core::{ActiveTheme, ControlState, Size, Surface, interaction};
use horizon_core::components::text::web_text;
use horizon_data::Counter;
use std::collections::HashSet;
use std::rc::Rc;

use crate::util::{hairline_bottom, tabular};

/// Diagnostic severity (web `Problem["severity"]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Severity {
    #[default]
    Error,
    Warning,
    Info,
    Hint,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Info => "Info",
            Severity::Hint => "Hint",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Severity::Error => IconName::Error,
            Severity::Warning => IconName::Warning,
            Severity::Info => IconName::Info,
            Severity::Hint => IconName::Help,
        }
    }
}

/// One diagnostic (web `Problem`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Problem {
    pub id: SharedString,
    pub severity: Severity,
    pub message: SharedString,
    pub file: SharedString,
    pub line: u32,
    pub column: Option<u32>,
    /// The tool that reported it (compiler, lint).
    pub source: Option<SharedString>,
    /// Label of an available fix: shows the lightbulb.
    pub quick_fix: Option<SharedString>,
}

impl Problem {
    pub fn new(
        id: impl Into<SharedString>,
        severity: Severity,
        message: impl Into<SharedString>,
        file: impl Into<SharedString>,
        line: u32,
    ) -> Self {
        Problem { id: id.into(), severity, message: message.into(), file: file.into(), line, ..Default::default() }
    }

    pub fn column(mut self, column: u32) -> Self {
        self.column = Some(column);
        self
    }

    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.source = Some(source.into());
        self
    }

    pub fn quick_fix(mut self, label: impl Into<SharedString>) -> Self {
        self.quick_fix = Some(label.into());
        self
    }
}

/// "3 errors · 4 warnings" (web `summarize`).
pub fn summarize(problems: &[Problem]) -> SharedString {
    if problems.is_empty() {
        return "No problems".into();
    }
    let n = |s: Severity| problems.iter().filter(|p| p.severity == s).count();
    let mut parts = Vec::new();
    let mut add = |count: usize, one: &str, many: &str| {
        if count > 0 {
            parts.push(format!("{count} {}", if count == 1 { one } else { many }));
        }
    };
    add(n(Severity::Error), "error", "errors");
    add(n(Severity::Warning), "warning", "warnings");
    add(n(Severity::Info), "info", "info");
    add(n(Severity::Hint), "hint", "hints");
    parts.join(" · ").into()
}

/// What a [`ProblemsList`] reports to `cx.subscribe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProblemsListEvent {
    /// Problem id (Enter or click).
    Open(SharedString),
    /// Problem id (the lightbulb).
    QuickFix(SharedString),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    /// Index into `files`.
    File(usize),
    /// Index into `problems`; `last` = the last row of an open group (adds the group's `pb-1`).
    Problem { index: usize, file: Option<usize>, last: bool },
}

type Listener = Rc<dyn Fn(&Problem, &mut Window, &mut App)>;

const PAD: f32 = 6.;
const GROUP: &str = "hz-problem-row";

pub struct ProblemsList {
    id: ElementId,
    problems: Vec<Problem>,
    group_by_file: bool,
    /// Files in first-appearance order with their problems' indexes.
    files: Vec<(SharedString, Vec<usize>)>,
    closed: HashSet<SharedString>,
    rows: Vec<Row>,
    summary: SharedString,
    list: ListState,
    focus: FocusHandle,
    current: Option<usize>,
    hovered: Option<usize>,
    /// Keyboard focus is on the current problem's lightbulb.
    on_fix: bool,
    on_open: Option<Listener>,
    on_quick_fix: Option<Listener>,
    /// (top, bottom) corner radii of the list's own fill.
    radius: (f32, f32),
}

impl EventEmitter<ProblemsListEvent> for ProblemsList {}

impl ProblemsList {
    pub fn new(id: impl Into<ElementId>, problems: impl IntoIterator<Item = Problem>, cx: &mut Context<Self>) -> Self {
        let mut this = ProblemsList {
            id: id.into(),
            problems: Vec::new(),
            group_by_file: true,
            files: Vec::new(),
            closed: HashSet::new(),
            rows: Vec::new(),
            summary: SharedString::default(),
            list: ListState::new(0, ListAlignment::Top, px(200.)),
            focus: cx.focus_handle().tab_stop(true),
            current: None,
            hovered: None,
            on_fix: false,
            on_open: None,
            on_quick_fix: None,
            radius: (0., 0.),
        };
        this.load(problems.into_iter().collect());
        this
    }

    /// Default true; false lists every problem with its file name.
    pub fn group_by_file(mut self, group: bool) -> Self {
        self.group_by_file = group;
        self.rebuild();
        self
    }

    /// Rounds the list's own `surface` fill: `top` and `bottom` corner radii (default 0). GPUI clips children to
    /// rectangles, so inside a rounded panel (web `overflow-hidden rounded-hz-tray`) pass the panel's radius for the
    /// corners the list touches.
    pub fn corner_radii(mut self, top: f32, bottom: f32) -> Self {
        self.radius = (top, bottom);
        self
    }

    pub fn on_open(mut self, f: impl Fn(&Problem, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    pub fn on_quick_fix(mut self, f: impl Fn(&Problem, &mut Window, &mut App) + 'static) -> Self {
        self.on_quick_fix = Some(Rc::new(f));
        self
    }

    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Visible row labels in order (file names and problem messages): what a user sees, for tests.
    pub fn visible_rows(&self) -> Vec<SharedString> {
        self.rows
            .iter()
            .map(|row| match *row {
                Row::File(f) => self.files[f].0.clone(),
                Row::Problem { index, .. } => self.problems[index].message.clone(),
            })
            .collect()
    }

    /// The keyboard-current row's label.
    pub fn current_row(&self) -> Option<SharedString> {
        let row = *self.rows.get(self.current?)?;
        Some(match row {
            Row::File(f) => self.files[f].0.clone(),
            Row::Problem { index, .. } => self.problems[index].message.clone(),
        })
    }

    pub fn is_file_open(&self, file: &str) -> bool {
        !self.closed.contains(file)
    }

    pub fn set_problems(&mut self, problems: impl IntoIterator<Item = Problem>, cx: &mut Context<Self>) {
        self.load(problems.into_iter().collect());
        cx.notify();
    }

    fn load(&mut self, problems: Vec<Problem>) {
        self.summary = summarize(&problems);
        self.files.clear();
        for (index, p) in problems.iter().enumerate() {
            match self.files.iter_mut().find(|(file, _)| *file == p.file) {
                Some((_, group)) => group.push(index),
                None => self.files.push((p.file.clone(), vec![index])),
            }
        }
        self.problems = problems;
        self.rebuild();
    }

    /// Recomputes the visible rows and resets the list (keeps the current row by identity when it survives).
    fn rebuild(&mut self) {
        let keep = self.current.and_then(|i| self.rows.get(i).copied());
        let mut rows = Vec::with_capacity(self.problems.len() + self.files.len());
        if self.group_by_file {
            for (f, (file, group)) in self.files.iter().enumerate() {
                rows.push(Row::File(f));
                if !self.closed.contains(file) {
                    let n = group.len();
                    rows.extend(group.iter().enumerate().map(|(j, &index)| Row::Problem { index, file: Some(f), last: j + 1 == n }));
                }
            }
        } else {
            rows.extend((0..self.problems.len()).map(|index| Row::Problem { index, file: None, last: false }));
        }
        self.rows = rows;
        self.current = keep.and_then(|row| self.rows.iter().position(|r| same(*r, row)));
        self.hovered = None;
        self.on_fix = false;
        let offset = self.list.logical_scroll_top();
        self.list.reset(self.rows.len());
        self.list.scroll_to(offset);
    }

    fn row_height(&self, row: Row, cx: &App) -> f32 {
        let base = cx.theme().space.row;
        match row {
            Row::Problem { last: true, .. } => base + 4.,
            _ => base,
        }
    }

    fn toggle(&mut self, file: usize, open: bool, cx: &mut Context<Self>) {
        let name = self.files[file].0.clone();
        let changed = if open { self.closed.remove(&name) } else { self.closed.insert(name) };
        if changed {
            self.rebuild();
            cx.notify();
        }
    }

    fn open(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let problem = self.problems[index].clone();
        cx.emit(ProblemsListEvent::Open(problem.id.clone()));
        if let Some(f) = self.on_open.clone() {
            f(&problem, window, cx);
        }
    }

    fn quick_fix(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let problem = self.problems[index].clone();
        cx.emit(ProblemsListEvent::QuickFix(problem.id.clone()));
        if let Some(f) = self.on_quick_fix.clone() {
            f(&problem, window, cx);
        }
    }

    fn move_to(&mut self, row: usize, cx: &mut Context<Self>) {
        self.current = Some(row);
        self.on_fix = false;
        self.list.scroll_to_reveal_item(row);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt || self.rows.is_empty() {
            return;
        }
        let key = event.keystroke.key.as_str();
        let cur = self.current.filter(|&c| c < self.rows.len()).unwrap_or(0);
        if self.on_fix {
            match key {
                "escape" | "left" => {
                    cx.stop_propagation();
                    self.on_fix = false;
                    cx.notify();
                }
                "enter" | "space" => {
                    cx.stop_propagation();
                    if let Row::Problem { index, .. } = self.rows[cur] {
                        self.quick_fix(index, window, cx);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.current.is_none() && matches!(key, "down" | "up") {
            cx.stop_propagation();
            self.move_to(0, cx);
            return;
        }
        if let Some(to) = crate::util::roving(key, "down", "up", cur, self.rows.len(), |_| false) {
            cx.stop_propagation();
            self.move_to(to, cx);
            return;
        }
        let row = self.rows[cur];
        match (key, row) {
            ("right", Row::File(f)) => {
                cx.stop_propagation();
                if self.closed.contains(&self.files[f].0) {
                    self.toggle(f, true, cx);
                } else if matches!(self.rows.get(cur + 1), Some(Row::Problem { .. })) {
                    self.move_to(cur + 1, cx);
                }
            }
            ("right", Row::Problem { index, .. }) => {
                if self.problems[index].quick_fix.is_some() {
                    cx.stop_propagation();
                    self.current = Some(cur);
                    self.on_fix = true;
                    cx.notify();
                }
            }
            ("left", Row::File(f)) => {
                cx.stop_propagation();
                self.toggle(f, false, cx);
            }
            ("left", Row::Problem { file: Some(f), .. }) => {
                cx.stop_propagation();
                if let Some(to) = self.rows.iter().position(|r| *r == Row::File(f)) {
                    self.move_to(to, cx);
                }
            }
            ("enter" | "space", Row::File(f)) => {
                cx.stop_propagation();
                self.current = Some(cur);
                let open = self.closed.contains(&self.files[f].0);
                self.toggle(f, open, cx);
            }
            ("enter" | "space", Row::Problem { index, .. }) => {
                cx.stop_propagation();
                self.current = Some(cur);
                self.open(index, window, cx);
            }
            _ => {}
        }
    }

    fn click(&mut self, row_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.current = Some(row_ix);
        self.on_fix = false;
        match self.rows[row_ix] {
            Row::File(f) => {
                let open = self.closed.contains(&self.files[f].0);
                self.toggle(f, open, cx);
            }
            Row::Problem { index, .. } => self.open(index, window, cx),
        }
        cx.notify();
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let row = self.rows[ix];
        let height = self.row_height(row, cx);
        let focused = self.focus.is_focused(window);
        let keyboard = focused && window.last_input_was_keyboard();
        let is_current = self.current == Some(ix);
        let ring = keyboard && is_current && !self.on_fix;
        let lit = self.hovered == Some(ix) || (self.hovered.is_none() && keyboard && is_current);
        let theme = cx.theme();
        let c = theme.color;
        let (row_h, chip, base) = (theme.space.row, theme.radius.chip, theme.text.base);
        let (sm, xs) = (theme.text.sm, theme.text.xs);
        let control_sm = theme.space.control_sm;
        let highlight = theme.depth.highlight.clone();

        let content = match row {
            Row::File(f) => {
                let (file, group) = &self.files[f];
                let open = !self.closed.contains(file);
                div()
                    .flex()
                    .items_center()
                    .gap(sp(6.))
                    .pl(sp(6.))
                    .pr(sp(8.))
                    .size_full()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(sp(16.))
                            .child(Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight }).size(sp(12.)).color(c.fg_subtle)),
                    )
                    .child(FileIcon::new(file_kind_from_name(file)).size(14.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c.fg)
                            .child(web_text(file.clone())),
                    )
                    .child(Counter::new(group.len() as u64))
            }
            Row::Problem { index, file, .. } => {
                let p = &self.problems[index];
                let hue = match p.severity {
                    Severity::Error => c.danger,
                    Severity::Warning => c.warning,
                    Severity::Info => c.info,
                    Severity::Hint => c.fg_subtle,
                };
                let show_file = file.is_none();
                let position: SharedString = format!("{}:{}", p.line, p.column.unwrap_or(1)).into();
                let fix = p.quick_fix.clone().map(|label| {
                    let show = self.on_fix && is_current;
                    let button = IconButton::new((self.id.clone(), SharedString::from(format!("fix-{}", p.id))), IconName::Lightbulb)
                        .label(SharedString::from(format!("Quick fix: {label}")))
                        .size(Size::Sm)
                        .tab_stop(false)
                        .when(show, |b| b.state(ControlState::Focused))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.quick_fix(index, window, cx);
                        }));
                    div().when(!show && !ring, |this| this.opacity(0.)).group_hover(GROUP, |s| s.opacity(1.)).child(button)
                });
                div()
                    .flex()
                    .items_center()
                    .gap(sp(8.))
                    .pl(sp(if show_file { 12. } else { 24. }))
                    .size_full()
                    .child(Icon::new(p.severity.icon()).size(sp(14.)).color(hue))
                    .child(div().min_w_0().truncate().text_color(c.fg).child(web_text(p.message.clone())))
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(sp(8.))
                            .pl(sp(8.))
                            .text_color(c.fg_muted)
                            .when(show_file, |this| {
                                this.child(
                                    div()
                                        .text_size(px(sm.size))
                                        .line_height(px(sm.line_height))
                                        .child(web_text(p.file.clone())),
                                )
                            })
                            .children(p.source.clone().map(|s| {
                                div().text_size(px(xs.size)).line_height(px(xs.line_height)).child(web_text(s))
                            }))
                            .child(
                                div()
                                    .text_size(px(sm.size))
                                    .line_height(px(sm.line_height))
                                    .font_features(tabular())
                                    .child(web_text(position)),
                            ),
                    )
                    .child(div().flex().flex_none().items_center().justify_center().w(px(control_sm)).children(fix))
            }
        };
        let row_id: ElementId = match row {
            Row::File(f) => (self.id.clone(), SharedString::from(format!("f:{}", self.files[f].0))).into(),
            Row::Problem { index, .. } => (self.id.clone(), SharedString::from(format!("p:{}", self.problems[index].id))).into(),
        };
        let selector = match row {
            Row::File(f) => format!("row-f:{}", self.files[f].0),
            Row::Problem { index, .. } => format!("row-p:{}", self.problems[index].id),
        };
        let item = div()
            .id(row_id)
            .debug_selector(move || selector)
            .group(GROUP)
            .relative()
            .flex()
            .w_full()
            .h(px(row_h))
            .rounded(px(chip))
            .text_size(px(base.size))
            .line_height(px(base.line_height))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let next = if *hovered { Some(ix) } else if this.hovered == Some(ix) { None } else { this.hovered };
                if this.hovered != next {
                    this.hovered = next;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.click(ix, window, cx)))
            .child(content)
            .when(ring, |this| this.child(interaction::focus_ring(chip, c.focus_ring)));
        let item = if lit { Surface::on(item, highlight, chip).into_any_element() } else { item.into_any_element() };
        div().w_full().h(px(height)).px(sp(PAD)).child(item).into_any_element()
    }
}

fn same(a: Row, b: Row) -> bool {
    match (a, b) {
        (Row::File(x), Row::File(y)) => x == y,
        (Row::Problem { index: x, .. }, Row::Problem { index: y, .. }) => x == y,
        _ => false,
    }
}

impl Focusable for ProblemsList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ProblemsList {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = theme.color;
        let (row, sm) = (theme.space.row, theme.text.sm);
        let summary = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(row))
            .px(sp(12.))
            .text_size(px(sm.size))
            .line_height(px(sm.line_height))
            .text_color(c.fg_muted)
            .shadow(vec![hairline_bottom(c.line)])
            .child(web_text(self.summary.clone()));
        let rows = list(self.list.clone(), cx.processor(|this, ix, window, cx| this.render_row(ix, window, cx)))
            .flex_1()
            .min_h_0()
            .py(sp(PAD));
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .rounded_t(px(self.radius.0))
            .rounded_b(px(self.radius.1))
            .bg(c.surface)
            .font_family(theme.font.sans.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered && this.hovered.is_some() {
                    this.hovered = None;
                    cx.notify();
                }
            }))
            .child(summary)
            .child(rows)
    }
}
