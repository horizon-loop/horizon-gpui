//! `DiffReview` (web `ai/DiffReview.tsx`, GPUIX `ai/DiffReview.tsx`): a review surface for a multi-file change: a
//! summary toolbar, then file cards of hunks, each hunk with Accept and Reject (shown while the pointer is over the
//! hunk or focus is inside it), unified or split. A decided hunk collapses to a one-line receipt that takes focus.
//!
//! Web look: the toolbar `hz-tray rounded-hz-card py-2 pl-3.5 pr-2 gap-3` ("N files changed" `+A` `−R`, a
//! Unified/Split segmented control, Reject all, Accept all (ai, check)). A file card `rounded-hz-card bg-hz-surface
//! shadow-hz-1` holds a Collapsible header (file icon, mono `sm` path, `+A −R` meta) and its hunks, each under a top
//! hairline: a 28 px `hover-2` header with the `@@` line (mono xs muted), then rows (mono `sm`, 20 px): two 40 px line
//! number columns (xs subtle), a 16 px sign (`+` success, `−` danger), the tokens; added rows on `success-tint`,
//! removed on `danger-tint` and struck through (`danger` 60%, leading indentation not struck). Split pairs each run
//! of removals with the additions after it in two columns (the right one behind a left hairline, an empty side on
//! `panel`); split cells wrap. Receipts: 32 px, accepted on `success-tint` in `success-fg` with a check, rejected
//! `fg-subtle` struck with a cross, then the `@@` line.
//!
//! **Performance.** The whole review is one flat row model (toolbar, gaps, file headers, hunk headers, line rows,
//! receipts) rendered either as plain children or, with [`DiffReview::max_height`], as one virtualized `list()`, so a
//! 2,000-line diff builds only the rows in view. Each card row paints its own slice of the card: the card's full
//! shadow stack on the row's box, clipped to the row's band (extended sideways, and past the card's first and last
//! row), so the slices join into one card with exact side and end shadows. Every hunk line is highlighted once (per
//! line, in the file's language, as the web) when files are set; rows turn those spans into text runs. A decision,
//! a view switch or a file toggle rebuilds the row model and splices only the changed range into the list.
//!
//! State: the entity holds the view (controlled through [`DiffReview::set_view`] or uncontrolled), local hunk
//! decisions (a hunk's own `status` wins), file open states, and the hovered hunk.
//!
//! Deviations: a unified hunk does not scroll sideways on its own (rows are separate list items): long lines are
//! clipped at the card edge. Not ported: the buttons' opacity transition (they appear at once).

use horizon_core::sp;
use horizon_chat::look::{Edge, hairline, tabular};
use gpui::{
    AnyElement, App, Context, Div, EventEmitter, FocusHandle, Font, FontWeight, IntoElement, ListAlignment,
    ListState, ParentElement, Render, SharedString, StrikethroughStyle, Styled, StyledText, TextRun, Window, div, font,
    list, prelude::*, px,
};
use horizon_actions::{SegmentedControl, SegmentedOption};
use horizon_core::components::text::web_text;
use horizon_core::components::{Button, ButtonVariant, FileIcon, FileKind, Icon, IconName, file_kind_from_name};
use horizon_core::{ActiveTheme, Size, Theme, Tone};
use horizon_navigation::Collapsible;
use horizon_text::{CodeText, HighlightedLine, Language, code_runs, highlight};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiffView {
    #[default]
    Unified,
    Split,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HunkStatus {
    #[default]
    Pending,
    Accepted,
    Rejected,
}

/// A reviewer's decision on one hunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HunkDecision {
    Accepted,
    Rejected,
}

impl HunkDecision {
    fn status(self) -> HunkStatus {
        match self {
            HunkDecision::Accepted => HunkStatus::Accepted,
            HunkDecision::Rejected => HunkStatus::Rejected,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LineChange {
    Added,
    Removed,
}

/// One line of a hunk: its text and whether it was added, removed or is context.
#[derive(Clone, Debug, PartialEq)]
pub struct DiffLine {
    pub text: SharedString,
    pub change: Option<LineChange>,
}

impl DiffLine {
    pub fn context(text: impl Into<SharedString>) -> Self {
        DiffLine { text: text.into(), change: None }
    }

    pub fn added(text: impl Into<SharedString>) -> Self {
        DiffLine { text: text.into(), change: Some(LineChange::Added) }
    }

    pub fn removed(text: impl Into<SharedString>) -> Self {
        DiffLine { text: text.into(), change: Some(LineChange::Removed) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffHunk {
    pub id: SharedString,
    /// The `@@ -a,b +c,d @@ context` line; its start numbers seed the line numbers.
    pub header: SharedString,
    pub lines: Vec<DiffLine>,
    /// Setting it controls the hunk; `None` lets the reviewer decide in place.
    pub status: Option<HunkStatus>,
}

impl DiffHunk {
    pub fn new(id: impl Into<SharedString>, header: impl Into<SharedString>, lines: impl IntoIterator<Item = DiffLine>) -> Self {
        DiffHunk { id: id.into(), header: header.into(), lines: lines.into_iter().collect(), status: None }
    }

    pub fn status(mut self, status: HunkStatus) -> Self {
        self.status = Some(status);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffFile {
    pub path: SharedString,
    pub kind: Option<FileKind>,
    pub added: usize,
    pub removed: usize,
    pub hunks: Vec<DiffHunk>,
}

impl DiffFile {
    /// Counts added and removed lines from the hunks.
    pub fn new(path: impl Into<SharedString>, hunks: impl IntoIterator<Item = DiffHunk>) -> Self {
        let hunks: Vec<DiffHunk> = hunks.into_iter().collect();
        let count = |change| hunks.iter().flat_map(|h| &h.lines).filter(|l| l.change == Some(change)).count();
        DiffFile { path: path.into(), kind: None, added: count(LineChange::Added), removed: count(LineChange::Removed), hunks }
    }

    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Overrides the counted totals (web `added` / `removed` are given, not derived).
    pub fn counts(mut self, added: usize, removed: usize) -> Self {
        self.added = added;
        self.removed = removed;
        self
    }
}

/// Line numbers from the header's start lines: context counts on both sides, removals on the old, additions on the
/// new (web `numbered`).
pub fn number_lines(hunk: &DiffHunk) -> Vec<(Option<u32>, Option<u32>)> {
    let (mut o, mut n) = parse_header(&hunk.header).unwrap_or((1, 1));
    hunk.lines
        .iter()
        .map(|line| match line.change {
            Some(LineChange::Removed) => {
                o += 1;
                (Some(o - 1), None)
            }
            Some(LineChange::Added) => {
                n += 1;
                (None, Some(n - 1))
            }
            None => {
                o += 1;
                n += 1;
                (Some(o - 1), Some(n - 1))
            }
        })
        .collect()
}

/// `@@ -(\d+)(,\d+)? \+(\d+)`.
fn parse_header(header: &str) -> Option<(u32, u32)> {
    let rest = header.strip_prefix("@@ -")?;
    let digits = |s: &str| -> Option<(u32, usize)> {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        (end > 0).then(|| (s[..end].parse().ok(), end)).and_then(|(v, e)| v.map(|v| (v, e)))
    };
    let (old, end) = digits(rest)?;
    let mut rest = &rest[end..];
    if let Some(r) = rest.strip_prefix(',') {
        let (_, e) = digits(r)?;
        rest = &r[e..];
    }
    let rest = rest.strip_prefix(" +")?;
    let (new, _) = digits(rest)?;
    Some((old, new))
}

/// Pairs each run of removals with the run of additions after it so the two columns line up (web `toSplit`).
/// Indices into the hunk's lines: `(before, after)`.
pub fn split_pairs(hunk: &DiffHunk) -> Vec<(Option<usize>, Option<usize>)> {
    let lines = &hunk.lines;
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].change.is_none() {
            out.push((Some(i), Some(i)));
            i += 1;
            continue;
        }
        let removed_start = i;
        while i < lines.len() && lines[i].change == Some(LineChange::Removed) {
            i += 1;
        }
        let removed = removed_start..i;
        let added_start = i;
        while i < lines.len() && lines[i].change == Some(LineChange::Added) {
            i += 1;
        }
        let added = added_start..i;
        for k in 0..removed.len().max(added.len()) {
            out.push(((k < removed.len()).then(|| removed.start + k), (k < added.len()).then(|| added.start + k)));
        }
    }
    out
}

/// Precomputed per hunk: highlighted lines, numbers, split pairs.
struct Prepared {
    lines: Vec<HighlightedLine>,
    numbers: Vec<(Option<u32>, Option<u32>)>,
    pairs: Vec<(Option<usize>, Option<usize>)>,
}

fn prepare(files: &[DiffFile]) -> Vec<Vec<Prepared>> {
    files
        .iter()
        .map(|file| {
            let language = Language::from_path(&file.path);
            file.hunks
                .iter()
                .map(|hunk| Prepared {
                    lines: hunk
                        .lines
                        .iter()
                        .map(|l| highlight(&l.text, language).into_iter().next().unwrap_or_else(|| HighlightedLine {
                            text: "".into(),
                            spans: Vec::new(),
                            diff: None,
                        }))
                        .collect(),
                    numbers: number_lines(hunk),
                    pairs: split_pairs(hunk),
                })
                .collect()
        })
        .collect()
}

/// One row of the flat model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Row {
    Toolbar,
    Gap,
    FileHeader { file: usize },
    HunkHeader { file: usize, hunk: usize },
    Pad { file: usize, hunk: usize, top: bool },
    Line { file: usize, hunk: usize, line: usize },
    Split { file: usize, hunk: usize, pair: usize },
    Receipt { file: usize, hunk: usize },
}

impl Row {
    /// A stable element key from the row's identity (not its index, which shifts when rows are spliced).
    fn key(self) -> usize {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish() as usize
    }

    fn hunk(self) -> Option<(usize, usize)> {
        match self {
            Row::HunkHeader { file, hunk }
            | Row::Pad { file, hunk, .. }
            | Row::Line { file, hunk, .. }
            | Row::Split { file, hunk, .. }
            | Row::Receipt { file, hunk } => Some((file, hunk)),
            _ => None,
        }
    }
}

/// Room around a card slice for its shadows (shadow-hz-1 reaches 8 px below and 4 px around).
const SHADOW_PAD: f32 = 10.;

pub enum DiffReviewEvent {
    ViewChange(DiffView),
    HunkDecision { file: usize, hunk: SharedString, decision: HunkDecision },
}

type DecisionHandler = Rc<dyn Fn(usize, &SharedString, HunkDecision, &mut Window, &mut App) + 'static>;
type BulkHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type ViewHandler = Rc<dyn Fn(DiffView, &mut Window, &mut App) + 'static>;

pub struct DiffReview {
    id: SharedString,
    files: Vec<DiffFile>,
    prepared: Vec<Vec<Prepared>>,
    view: DiffView,
    local: HashMap<(usize, SharedString), HunkDecision>,
    closed: Vec<bool>,
    rows: Vec<Row>,
    list: ListState,
    max_height: Option<f32>,
    hovered: Option<(usize, usize)>,
    /// Focus containers per hunk (keyed `file:hunk-id`): the Accept/Reject pair shows while focus is inside, and a
    /// decided hunk's receipt takes the focus.
    hunk_focus: HashMap<(usize, SharedString), FocusHandle>,
    on_hunk_decision: Option<DecisionHandler>,
    on_accept_all: Option<BulkHandler>,
    on_reject_all: Option<BulkHandler>,
    on_view_change: Option<ViewHandler>,
}

impl EventEmitter<DiffReviewEvent> for DiffReview {}

impl DiffReview {
    pub fn new(id: impl Into<SharedString>, files: impl IntoIterator<Item = DiffFile>, _cx: &mut Context<Self>) -> Self {
        let files: Vec<DiffFile> = files.into_iter().collect();
        let mut review = DiffReview {
            id: id.into(),
            prepared: prepare(&files),
            closed: vec![false; files.len()],
            files,
            view: DiffView::Unified,
            local: HashMap::new(),
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            max_height: None,
            hovered: None,
            hunk_focus: HashMap::new(),
            on_hunk_decision: None,
            on_accept_all: None,
            on_reject_all: None,
            on_view_change: None,
        };
        review.rebuild();
        review
    }

    pub fn default_view(mut self, view: DiffView) -> Self {
        self.view = view;
        self.rebuild();
        self
    }

    /// Caps the review's height; it scrolls inside, virtualized. Default: as tall as its rows (not virtualized).
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }

    pub fn on_hunk_decision(
        mut self,
        handler: impl Fn(usize, &SharedString, HunkDecision, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hunk_decision = Some(Rc::new(handler));
        self
    }

    /// The host owns bulk acceptance (set `status` on the hunks to reflect it). Without it every pending hunk is
    /// decided here and `on_hunk_decision` fires for each.
    pub fn on_accept_all(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_accept_all = Some(Rc::new(handler));
        self
    }

    pub fn on_reject_all(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reject_all = Some(Rc::new(handler));
        self
    }

    pub fn on_view_change(mut self, handler: impl Fn(DiffView, &mut Window, &mut App) + 'static) -> Self {
        self.on_view_change = Some(Rc::new(handler));
        self
    }

    pub fn view(&self) -> DiffView {
        self.view
    }

    pub fn files(&self) -> &[DiffFile] {
        &self.files
    }

    /// Controlled view update from the owner: emits nothing.
    pub fn set_view(&mut self, view: DiffView, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            self.rebuild();
            cx.notify();
        }
    }

    pub fn set_files(&mut self, files: impl IntoIterator<Item = DiffFile>, cx: &mut Context<Self>) {
        self.files = files.into_iter().collect();
        self.prepared = prepare(&self.files);
        self.closed = vec![false; self.files.len()];
        self.local.clear();
        self.hunk_focus.clear();
        self.hovered = None;
        self.rows.clear();
        self.list.reset(0);
        self.rebuild();
        cx.notify();
    }

    /// A hunk's status now: its own `status`, else the local decision, else pending.
    pub fn hunk_status(&self, file: usize, hunk: usize) -> HunkStatus {
        let h = &self.files[file].hunks[hunk];
        h.status.or_else(|| self.local.get(&(file, h.id.clone())).map(|d| d.status())).unwrap_or_default()
    }

    /// Hunks still pending, as `(file, hunk)` indices.
    pub fn pending(&self) -> Vec<(usize, usize)> {
        self.files
            .iter()
            .enumerate()
            .flat_map(|(fi, f)| (0..f.hunks.len()).map(move |hi| (fi, hi)))
            .filter(|&(fi, hi)| self.hunk_status(fi, hi) == HunkStatus::Pending)
            .collect()
    }

    /// Number of rows in the flat model (perf diagnostics).
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Rebuilds the row model; splices only the changed range into the list.
    fn rebuild(&mut self) {
        let mut rows = vec![Row::Toolbar];
        for (fi, file) in self.files.iter().enumerate() {
            rows.push(Row::Gap);
            rows.push(Row::FileHeader { file: fi });
            if self.closed[fi] {
                continue;
            }
            for hi in 0..file.hunks.len() {
                if self.hunk_status(fi, hi) != HunkStatus::Pending {
                    rows.push(Row::Receipt { file: fi, hunk: hi });
                    continue;
                }
                rows.push(Row::HunkHeader { file: fi, hunk: hi });
                rows.push(Row::Pad { file: fi, hunk: hi, top: true });
                let prepared = &self.prepared[fi][hi];
                match self.view {
                    DiffView::Unified => {
                        rows.extend((0..prepared.lines.len()).map(|line| Row::Line { file: fi, hunk: hi, line }))
                    }
                    DiffView::Split => {
                        rows.extend((0..prepared.pairs.len()).map(|pair| Row::Split { file: fi, hunk: hi, pair }))
                    }
                }
                rows.push(Row::Pad { file: fi, hunk: hi, top: false });
            }
        }
        let old = std::mem::replace(&mut self.rows, rows);
        let prefix = old.iter().zip(&self.rows).take_while(|(a, b)| a == b).count();
        let max_suffix = old.len().min(self.rows.len()) - prefix;
        let suffix =
            old.iter().rev().zip(self.rows.iter().rev()).take(max_suffix).take_while(|(a, b)| a == b).count();
        if self.list.item_count() != old.len() {
            self.list.reset(self.rows.len());
        } else if prefix + suffix < old.len().max(self.rows.len()) || old.len() != self.rows.len() {
            self.list.splice(prefix..old.len() - suffix, self.rows.len() - suffix - prefix);
        }
    }

    fn focus_for(&mut self, file: usize, hunk: usize, cx: &mut Context<Self>) -> FocusHandle {
        let key = (file, self.files[file].hunks[hunk].id.clone());
        self.hunk_focus.entry(key).or_insert_with(|| cx.focus_handle()).clone()
    }

    fn decide(&mut self, file: usize, hunk: usize, decision: HunkDecision, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.files[file].hunks[hunk].id.clone();
        let focus = self.focus_for(file, hunk, cx);
        let refocus = focus.contains_focused(window, cx);
        self.local.insert((file, id.clone()), decision);
        self.rebuild();
        if refocus {
            window.focus(&focus, cx);
        }
        cx.emit(DiffReviewEvent::HunkDecision { file, hunk: id.clone(), decision });
        if let Some(handler) = self.on_hunk_decision.clone() {
            handler(file, &id, decision, window, cx);
        }
        cx.notify();
    }

    /// Accept all (the toolbar button): the host's `on_accept_all`, else every pending hunk accepted here.
    pub fn accept_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.decide_all(HunkDecision::Accepted, window, cx);
    }

    /// Reject all (the toolbar button): the host's `on_reject_all`, else every pending hunk rejected here.
    pub fn reject_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.decide_all(HunkDecision::Rejected, window, cx);
    }

    fn decide_all(&mut self, decision: HunkDecision, window: &mut Window, cx: &mut Context<Self>) {
        let host = match decision {
            HunkDecision::Accepted => self.on_accept_all.clone(),
            HunkDecision::Rejected => self.on_reject_all.clone(),
        };
        if let Some(host) = host {
            host(window, cx);
            return;
        }
        let pending = self.pending();
        let refocus = pending.first().copied().filter(|_| {
            self.hunk_focus.values().any(|h| h.contains_focused(window, cx))
        });
        for &(fi, hi) in &pending {
            self.local.insert((fi, self.files[fi].hunks[hi].id.clone()), decision);
        }
        self.rebuild();
        if let Some((fi, hi)) = refocus {
            let focus = self.focus_for(fi, hi, cx);
            window.focus(&focus, cx);
        }
        for (fi, hi) in pending {
            let id = self.files[fi].hunks[hi].id.clone();
            cx.emit(DiffReviewEvent::HunkDecision { file: fi, hunk: id.clone(), decision });
            if let Some(handler) = self.on_hunk_decision.clone() {
                handler(fi, &id, decision, window, cx);
            }
        }
        cx.notify();
    }

    fn set_view_from_user(&mut self, view: DiffView, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == view {
            return;
        }
        self.view = view;
        self.rebuild();
        cx.emit(DiffReviewEvent::ViewChange(view));
        if let Some(handler) = self.on_view_change.clone() {
            handler(view, window, cx);
        }
        cx.notify();
    }

    fn hover(&mut self, hunk: Option<(usize, usize)>, cx: &mut Context<Self>) {
        if self.hovered != hunk {
            self.hovered = hunk;
            cx.notify();
        }
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let row = self.rows[ix];
        let content = match row {
            Row::Toolbar => return self.toolbar(cx).into_any_element(),
            Row::Gap => return div().h(sp(12.)).into_any_element(),
            Row::FileHeader { file } => self.file_header(file, cx),
            Row::HunkHeader { file, hunk } => self.hunk_header(file, hunk, window, cx),
            Row::Pad { .. } => div().h(sp(4.)),
            Row::Line { file, hunk, line } => self.unified_line(file, hunk, line, ix, cx),
            Row::Split { file, hunk, pair } => self.split_line(file, hunk, pair, cx),
            Row::Receipt { file, hunk } => self.receipt(file, hunk, ix, cx),
        };
        let first = matches!(row, Row::FileHeader { .. });
        let last = self.rows.get(ix + 1).is_none_or(|r| matches!(r, Row::Gap));
        let hunk = row.hunk();
        let content = content.id(("diff-row", row.key())).on_hover(cx.listener(move |review, hovered: &bool, _, cx| {
            if *hovered {
                review.hover(hunk, cx);
            }
        }));
        slice(content, first, last, cx.theme()).into_any_element()
    }

    fn toolbar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let pending = !self.pending().is_empty();
        let added: usize = self.files.iter().map(|f| f.added).sum();
        let removed: usize = self.files.iter().map(|f| f.removed).sum();
        let n = self.files.len();
        let id = self.id.clone();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let tray = theme.depth.tray.clone();
        let base = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(sp(12.))
            .py(sp(8.))
            // web: pl-3.5
            .pl(sp(14.))
            .pr(sp(8.));
        horizon_core::Surface::on(base, tray, theme.radius.card)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_1()
                    .items_center()
                    .gap(sp(8.))
                    .text_size(px(t.base.size))
                    .line_height(px(t.base.line_height))
                    .text_color(c.fg)
                    .font_features(tabular())
                    .child(web_text(format!("{n} {} changed", if n == 1 { "file" } else { "files" })))
                    .child(div().text_color(Tone::Success.colors(theme).fg).child(web_text(format!("+{added}"))))
                    .child(div().text_color(Tone::Danger.colors(theme).fg).child(web_text(format!("\u{2212}{removed}")))),
            )
            .child(
                SegmentedControl::new(SharedString::from(format!("{id}-view")), [
                    SegmentedOption::new("unified", "Unified"),
                    SegmentedOption::new("split", "Split"),
                ])
                .size(Size::Sm)
                .aria_label("Diff view")
                .value(match self.view {
                    DiffView::Unified => "unified",
                    DiffView::Split => "split",
                })
                .on_value_change(cx.listener(|review, value: &SharedString, window, cx| {
                    let view = if value.as_ref() == "split" { DiffView::Split } else { DiffView::Unified };
                    review.set_view_from_user(view, window, cx);
                })),
            )
            .child(
                Button::new(SharedString::from(format!("{id}-reject-all")), "Reject all")
                    .size(Size::Sm)
                    .disabled(!pending)
                    .on_click(cx.listener(|review, _, window, cx| review.decide_all(HunkDecision::Rejected, window, cx))),
            )
            .child(
                Button::new(SharedString::from(format!("{id}-accept-all")), "Accept all")
                    .size(Size::Sm)
                    .variant(ButtonVariant::Ai)
                    .leading(IconName::Check)
                    .disabled(!pending)
                    .on_click(cx.listener(|review, _, window, cx| review.decide_all(HunkDecision::Accepted, window, cx))),
            )
    }

    fn file_header(&mut self, file: usize, cx: &mut Context<Self>) -> Div {
        let f = &self.files[file];
        let open = !self.closed[file];
        let kind = f.kind.unwrap_or_else(|| file_kind_from_name(&f.path));
        let theme = cx.theme();
        let t = &theme.text;
        let title = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(sp(8.))
            .child(FileIcon::new(kind))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(theme.font.mono.clone())
                    .text_size(px(t.sm.size))
                    .line_height(px(t.sm.line_height))
                    .child(web_text(f.path.clone())),
            );
        let meta = div()
            .flex()
            .gap(sp(8.))
            .font_features(tabular())
            .text_size(px(t.sm.size))
            .line_height(px(t.sm.line_height))
            .child(div().text_color(Tone::Success.colors(theme).fg).child(web_text(format!("+{}", f.added))))
            .child(div().text_color(Tone::Danger.colors(theme).fg).child(web_text(format!("\u{2212}{}", f.removed))));
        div().child(
            Collapsible::new(SharedString::from(format!("{}-file-{}", self.id, f.path)))
                .title_element(title)
                .meta_element(meta)
                .open(open)
                .on_open_change(cx.listener(move |review, open: &bool, _, cx| {
                    review.closed[file] = !*open;
                    review.rebuild();
                    cx.notify();
                })),
        )
    }

    fn hunk_header(&mut self, file: usize, hunk: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let focus = self.focus_for(file, hunk, cx);
        let show = self.hovered == Some((file, hunk)) || focus.contains_focused(window, cx);
        let h = &self.files[file].hunks[hunk];
        let key = format!("{}-{}-{}", self.id, file, h.id);
        let header = h.header.clone();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let (danger, success) = (Tone::Danger.colors(theme).fg, Tone::Success.colors(theme).fg);
        let buttons = div()
            .absolute()
            .right(px(8.))
            .top(px(2.))
            .flex()
            .gap(sp(4.))
            .when(!show, |this| this.opacity(0.))
            .child(
                Button::new(SharedString::from(format!("{key}-reject")), "Reject")
                    .size(Size::Sm)
                    .aria_label("Reject hunk")
                    .leading_element(Icon::new(IconName::Close).size(sp(14.)).color(danger))
                    .on_click(cx.listener(move |review, _, window, cx| {
                        review.decide(file, hunk, HunkDecision::Rejected, window, cx)
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("{key}-accept")), "Accept")
                    .size(Size::Sm)
                    .aria_label("Accept hunk")
                    .leading_element(Icon::new(IconName::Check).size(sp(14.)).color(success))
                    .on_click(cx.listener(move |review, _, window, cx| {
                        review.decide(file, hunk, HunkDecision::Accepted, window, cx)
                    })),
            );
        div()
            .relative()
            .track_focus(&focus)
            .shadow(vec![hairline(Edge::Top, c.line)])
            .child(
                div()
                    .flex()
                    .h(sp(28.))
                    .items_center()
                    .bg(c.hover_2)
                    .px(sp(12.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .font_family(theme.font.mono.clone())
                            .text_size(px(t.xs.size))
                            .line_height(px(t.xs.line_height))
                            .text_color(c.fg_muted)
                            .child(web_text(header)),
                    ),
            )
            .child(buttons)
    }

    /// The line's text with syntax runs; removed lines are struck after their indentation. An empty line is one
    /// space (it keeps the row's line box).
    fn code(&self, line: &HighlightedLine, removed: bool, mono: &Font, theme: &Theme) -> (SharedString, Vec<TextRun>) {
        let c = &theme.color;
        if line.text.is_empty() {
            let run =
                TextRun { len: 1, font: mono.clone(), color: c.fg, background_color: None, underline: None, strikethrough: None };
            return (" ".into(), vec![run]);
        }
        let mut runs = code_runs(line, mono, c);
        if removed {
            let indent = line.text.len() - line.text.trim_start().len();
            runs = strike_after(runs, indent, StrikethroughStyle { thickness: px(1.), color: Some(c.danger.opacity(0.6)) });
        }
        (SharedString::from(line.text.to_string()), runs)
    }

    fn number(&self, n: Option<u32>, theme: &Theme) -> Div {
        let t = &theme.text;
        div()
            .w(sp(40.))
            .flex_none()
            .px(sp(8.))
            .flex()
            .justify_end()
            .text_size(px(t.xs.size))
            .line_height(px(20.))
            .text_color(theme.color.fg_subtle)
            .font_features(tabular())
            .children(n.map(|n| web_text(n.to_string())))
    }

    fn unified_line(&mut self, file: usize, hunk: usize, line: usize, ix: usize, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let c = &theme.color;
        let p = &self.prepared[file][hunk];
        let change = self.files[file].hunks[hunk].lines[line].change;
        let (old, new) = p.numbers[line];
        let mono = font(theme.font.mono.clone());
        // The card's last line rounds its tint into the card corner (the 4 px pad below it).
        let ends_card = self.rows.get(ix + 2).is_none_or(|r| matches!(r, Row::Gap));
        let (tint, sign, sign_color) = match change {
            Some(LineChange::Added) => (Some(c.success_tint), "+", Tone::Success.colors(theme).fg),
            Some(LineChange::Removed) => (Some(c.danger_tint), "\u{2212}", Tone::Danger.colors(theme).fg),
            None => (None, "", c.fg),
        };
        // The tint goes on an inner box: `slice` paints the card's surface fill on the returned row itself.
        let row = div()
            .flex()
            .h(sp(20.))
            .overflow_hidden()
            .font_family(theme.font.mono.clone())
            .text_size(px(theme.text.sm.size))
            .line_height(px(20.))
            .when_some(tint, |this, tint| this.bg(tint))
            .when(ends_card && tint.is_some(), |this| this.rounded_b(px(theme.radius.card - 4.)))
            .child(self.number(old, theme))
            .child(self.number(new, theme))
            .child(div().w(sp(16.)).flex_none().flex().justify_center().text_color(sign_color).child(web_text(sign)))
            .child({
                // Unwrapped: shaped once per process (`CodeText`), not again on every revisit.
                let (text, runs) = self.code(&p.lines[line], change == Some(LineChange::Removed), &mono, theme);
                div().flex_none().pr(sp(12.)).child(CodeText::new(text, runs))
            });
        div().child(row)
    }

    fn split_line(&mut self, file: usize, hunk: usize, pair: usize, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let c = &theme.color;
        let p = &self.prepared[file][hunk];
        let lines = &self.files[file].hunks[hunk].lines;
        let (before, after) = p.pairs[pair];
        let mono = font(theme.font.mono.clone());
        let cell = |side_after: bool, row: Option<usize>| {
            let change = row.and_then(|i| lines[i].change);
            let number = row.and_then(|i| if side_after { p.numbers[i].1 } else { p.numbers[i].0 });
            let bg = match (row, change) {
                (None, _) => Some(c.panel),
                (_, Some(LineChange::Added)) => Some(c.success_tint),
                (_, Some(LineChange::Removed)) => Some(c.danger_tint),
                _ => None,
            };
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .when_some(bg, |this, bg| this.bg(bg))
                .when(side_after, |this| this.shadow(vec![hairline(Edge::Left, c.line)]))
                .child(self.number(number, theme))
                .when_some(row, |this, i| {
                    let (text, runs) = self.code(&p.lines[i], lines[i].change == Some(LineChange::Removed), &mono, theme);
                    this.child(div().min_w_0().flex_1().pr(sp(12.)).child(web_text(StyledText::new(text).with_runs(runs))))
                })
        };
        div()
            .flex()
            .font_family(theme.font.mono.clone())
            .text_size(px(theme.text.sm.size))
            .line_height(px(20.))
            .child(cell(false, before))
            .child(cell(true, after))
    }

    fn receipt(&mut self, file: usize, hunk: usize, ix: usize, cx: &mut Context<Self>) -> Div {
        let focus = self.focus_for(file, hunk, cx);
        let status = self.hunk_status(file, hunk);
        let header = self.files[file].hunks[hunk].header.clone();
        let ends_card = self.rows.get(ix + 1).is_none_or(|r| matches!(r, Row::Gap));
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let accepted = status == HunkStatus::Accepted;
        div()
            .track_focus(&focus)
            .shadow(vec![hairline(Edge::Top, c.line)])
            .child(
                div()
                    .flex()
                    .h(sp(32.))
                    .items_center()
                    .gap(sp(8.))
                    .px(sp(12.))
                    .text_size(px(t.sm.size))
                    .line_height(px(t.sm.line_height))
                    .when(ends_card, |this| this.rounded_b(px(theme.radius.card)))
                    .map(|this| {
                        if accepted {
                            this.bg(c.success_tint).text_color(c.success_fg)
                        } else {
                            this.text_color(c.fg_subtle).line_through()
                        }
                    })
                    .child(Icon::new(if accepted { IconName::Check } else { IconName::Close }).size(sp(14.)))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .child(web_text(if accepted { "Accepted" } else { "Rejected" })),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .font_family(theme.font.mono.clone())
                            .text_size(px(t.xs.size))
                            .line_height(px(t.xs.line_height))
                            .child(web_text(header)),
                    ),
            )
    }
}

/// `runs` with a strikethrough on every byte from `from` on (a run straddling `from` is split).
pub(crate) fn strike_after(runs: Vec<TextRun>, from: usize, style: StrikethroughStyle) -> Vec<TextRun> {
    let mut out = Vec::with_capacity(runs.len() + 1);
    let mut at = 0;
    for run in runs {
        let end = at + run.len;
        if end <= from {
            out.push(run);
        } else if at >= from {
            out.push(TextRun { strikethrough: Some(style), ..run });
        } else {
            let lead = from - at;
            out.push(TextRun { len: lead, ..run.clone() });
            out.push(TextRun { len: run.len - lead, strikethrough: Some(style), ..run });
        }
        at = end;
    }
    out
}

/// One card row's slice of its file card: the card fill and full shadow stack on the row's box, clipped to the row's
/// band widened by [`SHADOW_PAD`] sideways (and past the card's first and last row), so slices join seamlessly.
fn slice(content: gpui::Stateful<Div>, first: bool, last: bool, theme: &Theme) -> Div {
    let radius = theme.radius.card;
    let depth = &theme.depth.elevation[1];
    let face = content
        .relative()
        .bg(theme.color.surface)
        .shadow(depth.box_shadows())
        .when(first, |this| this.rounded_t(px(radius)))
        .when(last, |this| this.rounded_b(px(radius)));
    div()
        .overflow_hidden()
        .mx(sp(-SHADOW_PAD))
        .px(sp(SHADOW_PAD))
        .when(first, |this| this.mt(sp(-SHADOW_PAD)).pt(sp(SHADOW_PAD)))
        .when(last, |this| this.mb(sp(-SHADOW_PAD)).pb(sp(SHADOW_PAD)))
        .child(face)
}

impl Render for DiffReview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let root = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .min_w_0()
            .font_family(theme.font.sans.clone())
            .on_hover(cx.listener(|review, hovered: &bool, _, cx| {
                if !*hovered {
                    review.hover(None, cx);
                }
            }));
        match self.max_height {
            Some(height) => root.h(px(height)).child(
                div()
                    .size_full()
                    .mx(sp(-SHADOW_PAD))
                    .child(list(self.list.clone(), cx.processor(Self::render_row)).size_full().px(sp(SHADOW_PAD))),
            ),
            None => {
                let rows: Vec<AnyElement> = (0..self.rows.len()).map(|ix| self.render_row(ix, window, cx)).collect();
                root.children(rows)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_numbers() {
        assert_eq!(parse_header("@@ -41,6 +40,8 @@ fun post"), Some((41, 40)));
        assert_eq!(parse_header("@@ -7 +9 @@"), Some((7, 9)));
        assert_eq!(parse_header("@@ InvoiceService.kt"), None);
    }

    #[test]
    fn pairs_line_up_runs() {
        let hunk = DiffHunk::new("h", "@@ -1,4 +1,5 @@", [
            DiffLine::context("a"),
            DiffLine::removed("b"),
            DiffLine::added("c"),
            DiffLine::added("d"),
            DiffLine::context("e"),
        ]);
        assert_eq!(split_pairs(&hunk), vec![(Some(0), Some(0)), (Some(1), Some(2)), (None, Some(3)), (Some(4), Some(4))]);
        assert_eq!(number_lines(&hunk), vec![(Some(1), Some(1)), (Some(2), None), (None, Some(2)), (None, Some(3)), (Some(3), Some(4))]);
    }
}
