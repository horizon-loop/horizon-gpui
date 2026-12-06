//! `Markdown` (web `ai/Markdown.tsx`): paragraphs, bold, italic, code, links, lists, quotes, headings, fenced code
//! (as [`CodeBlock`]) and tables. Source HTML is shown as text, never interpreted. Links are http, https and mailto
//! targets only (`horizon_core::url`), opened with the platform handler on click; relative paths, `#` anchors and
//! other schemes show their label as plain text.
//!
//! Parsing is `horizon-text`'s `MarkdownDoc` (CommonMark + GFM): finished text comes from the app-wide content cache
//! (`horizon_text::markdown`, one hash + compare per render); streaming text is parsed in streaming mode (dangling
//! `**` / `*` / backtick openers on the last line hidden, web `hideDangling`).
//!
//! Web: root `flex min-w-0 flex-col gap-3 text-hz-md text-hz-fg`; headings xl / lg / md / md / base / base semibold;
//! `ul` `list-disc pl-5 gap-1 marker:text-hz-fg-subtle`, `ol` `list-decimal ... marker:text-hz-fg-muted`; quote
//! `border-l-2 border-hz-line-strong pl-3 text-hz-fg-muted`; inline code `bg-hz-inset font-hz-mono`; links
//! `text-hz-accent-fg`; tables `rounded-hz-card bg-hz-inset text-hz-base`, cells `px-3 py-1.5`, head semibold `fg`,
//! body `fg-muted`, rows `hz-hairline-t`. While streaming, the last block's text fades out over its last 3.5em
//! (`hz-stream-tail`) and the caret follows it.
//!
//! Each block renders on its own ([`block_element`]), so a long conversation can show one block per `list()` row
//! (ChatThread does).

use horizon_core::sp;
use crate::chips::{CARET_H, CARET_W, caret_bar};
use crate::code_block::CodeBlock;
use crate::fonts::{inline_code, register_inline_fonts};
use crate::look::{Edge, hairline};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, InteractiveText, IntoElement, ParentElement, RenderOnce,
    SharedString, StyleRefinement, Styled, StyledText, TextRun, Window, canvas, div, fill, point, prelude::*, px, size,
};
use horizon_core::components::text::web_text;
use horizon_core::{ActiveTheme, url};
use horizon_text::{Block, BlockKind, CodeFence, Inline, InlineTheme, MarkdownDoc, Table, TableAlign, inline_runs};
use std::rc::Rc;
use std::sync::Arc;

pub(crate) type CopyCode = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

/// Gap between blocks (web `gap-3`).
pub(crate) const BLOCK_GAP: f32 = 12.;
/// Web `hz-stream-tail`: the faded end of streaming text, in em.
const TAIL_EM: f32 = 3.5;

/// What the last block of a streaming answer carries.
#[derive(Clone, Default)]
pub(crate) struct BlockTail {
    /// Fade the end of the text (web `hz-stream-tail`).
    pub fade: bool,
    /// Draw the caret after the text.
    pub caret: bool,
}

/// How blocks render: fence Copy callback, and whether fences are still arriving.
#[derive(Clone, Default)]
pub(crate) struct BlockOptions {
    pub on_copy_code: Option<CopyCode>,
    /// The doc is streaming: an unclosed fence is highlighted directly (not cached).
    pub streaming: bool,
}

#[derive(IntoElement)]
pub struct Markdown {
    id: ElementId,
    source: SharedString,
    streaming: bool,
    caret: bool,
    inherit_color: bool,
    on_copy_code: Option<CopyCode>,
    style: StyleRefinement,
}

impl Markdown {
    /// `id` keys the fences' Copy state and the links; unique among siblings.
    pub fn new(id: impl Into<ElementId>, source: impl Into<SharedString>) -> Self {
        Markdown {
            id: id.into(),
            source: source.into(),
            streaming: false,
            caret: false,
            inherit_color: false,
            on_copy_code: None,
            style: StyleRefinement::default(),
        }
    }

    /// The text is still arriving: dangling openers hidden, the last block's tail faded.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// Draws the streaming caret at the end of the last block (web `trailing={<Caret/>}`).
    pub fn caret(mut self, caret: bool) -> Self {
        self.caret = caret;
        self
    }

    /// Text in the surrounding text colour instead of `fg` (web `className="text-inherit"`, as A2UI's markdown `Text`
    /// sets it: muted in a tab panel). Quotes, list markers and tables keep their own colours.
    pub fn inherit_color(mut self) -> Self {
        self.inherit_color = true;
        self
    }

    /// Called with the code when a fenced block's Copy button is pressed.
    pub fn on_copy_code(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_copy_code = Some(Rc::new(handler));
        self
    }
}

impl Styled for Markdown {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Markdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Markdown { id, source, streaming, caret, inherit_color, on_copy_code, style } = self;
        let doc: Arc<MarkdownDoc> =
            if streaming { Arc::new(MarkdownDoc::streaming(&source)) } else { horizon_text::markdown(&source, cx) };
        let options = BlockOptions { on_copy_code, streaming };
        let blocks = doc.blocks();
        let last = blocks.len().saturating_sub(1);
        let mut children: Vec<AnyElement> = Vec::with_capacity(blocks.len() + 1);
        if blocks.is_empty() && caret {
            children.push(div().h(px(cx.theme().text.md.line_height)).child(standalone_caret()).into_any_element());
        }
        // The text colour where the Markdown sits (render runs inside the parents' text style).
        let ink = if inherit_color { window.text_style().color } else { cx.theme().color.fg };
        for (ix, block) in blocks.iter().enumerate() {
            let tail = if ix == last { BlockTail { fade: streaming, caret } } else { BlockTail::default() };
            let block_id = ElementId::NamedChild(Arc::new(id.clone()), SharedString::from(format!("b{}", block.id.0)));
            children.push(kind_element(block_id, &block.kind, &tail, &options, ink, window, cx));
        }
        let md = cx.theme().text.md;
        let mut root = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(sp(BLOCK_GAP))
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .text_color(ink)
            .children(children);
        root.style().refine(&style);
        root
    }
}

/// One block of a parsed document, for hosts that virtualize long documents (one `list()` row per block, keyed by
/// [`horizon_text::Block::fingerprint`]). Spacing between blocks (web `gap-3`, 12px) is the host's.
#[derive(IntoElement)]
pub struct MarkdownBlock {
    id: ElementId,
    doc: Arc<MarkdownDoc>,
    index: usize,
}

impl MarkdownBlock {
    pub fn new(id: impl Into<ElementId>, doc: Arc<MarkdownDoc>, index: usize) -> Self {
        MarkdownBlock { id: id.into(), doc, index }
    }
}

impl RenderOnce for MarkdownBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(block) = self.doc.blocks().get(self.index) else { return div().into_any_element() };
        let (md, fg) = (cx.theme().text.md, cx.theme().color.fg);
        let el = block_element(self.id, block, &BlockTail::default(), &BlockOptions::default(), window, cx);
        div().min_w_0().text_size(px(md.size)).line_height(px(md.line_height)).text_color(fg).child(el).into_any_element()
    }
}

/// The caret on its own line (web `<div>{trail}</div>` after a fence or table, or with no text yet).
pub(crate) fn standalone_caret() -> Div {
    div().flex().pl(sp(2.)).pt(sp(2.)).child(div().child(CaretBar))
}

/// A caret bar that reads the theme at paint (so callers need no `cx`).
#[derive(IntoElement)]
struct CaretBar;

impl RenderOnce for CaretBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        caret_bar(cx.theme().color.ai_2)
    }
}

/// One block (no outer spacing): web Markdown sizes in the inherited `text-hz-md` style.
pub(crate) fn block_element(
    id: ElementId,
    block: &Block,
    tail: &BlockTail,
    options: &BlockOptions,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    kind_element(id, &block.kind, tail, options, cx.theme().color.fg, window, cx)
}

fn child_id(id: &ElementId, name: impl Into<SharedString>) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

pub(crate) fn inline_theme(cx: &App) -> InlineTheme {
    let theme = cx.theme();
    InlineTheme::new(theme.font.sans.clone(), theme.font.mono.clone(), &theme.color)
}

/// [`inline_theme`] with body and code text in `ink`.
fn inked_theme(ink: Hsla, cx: &App) -> InlineTheme {
    let mut it = inline_theme(cx);
    it.color = ink;
    it.code_color = ink;
    it
}

/// One block in body text colour `ink` (`fg`, or the surrounding colour with [`Markdown::inherit_color`]).
fn kind_element(
    id: ElementId,
    kind: &BlockKind,
    tail: &BlockTail,
    options: &BlockOptions,
    ink: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let c = &theme.color;
    let (muted, subtle, line_strong, line) = (c.fg_muted, c.fg_subtle, c.line_strong, c.line);
    let text = theme.text;
    match kind {
        BlockKind::Paragraph(inline) => {
            let it = inked_theme(ink, cx);
            inline_element(id, inline, &it, text.md.size, tail, window, cx)
        }
        BlockKind::Heading { level, text: inline } => {
            let step = match level {
                1 => text.xl,
                2 => text.lg,
                3 | 4 => text.md,
                _ => text.base,
            };
            let mut it = inked_theme(ink, cx);
            it.font.weight = FontWeight::SEMIBOLD;
            div()
                .text_size(px(step.size))
                .line_height(px(step.line_height))
                .child(inline_element(id, inline, &it, step.size, tail, window, cx))
                .into_any_element()
        }
        BlockKind::Quote(children) => {
            let last = children.len().saturating_sub(1);
            let items: Vec<AnyElement> = children
                .iter()
                .enumerate()
                .map(|(ix, child)| {
                    let t = if ix == last { tail.clone() } else { BlockTail::default() };
                    quote_child(child_id(&id, format!("q{ix}")), child, &t, options, ink, window, cx)
                })
                .collect();
            div()
                .border_l_2()
                .border_color(line_strong)
                .pl(sp(12.))
                .text_color(muted)
                .flex()
                .flex_col()
                .gap(sp(BLOCK_GAP))
                .children(items)
                .into_any_element()
        }
        BlockKind::List(list) => {
            let ordered = list.start.is_some();
            let marker_color = if ordered { muted } else { subtle };
            let md = text.md;
            let last = list.items.len().saturating_sub(1);
            let items: Vec<AnyElement> = list
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let marker: AnyElement = match (list.start, item.task) {
                        (_, Some(done)) => div()
                            .text_color(marker_color)
                            .child(web_text(if done { "☑" } else { "☐" }))
                            .into_any_element(),
                        // Chrome's UA style gives `::marker` tabular figures.
                        (Some(n), None) => div()
                            .text_color(marker_color)
                            .font_features(crate::look::tabular())
                            .child(web_text(format!("{}.", n + i as u64)))
                            .into_any_element(),
                        // Chrome's disc: a 4.5px circle centred on the x-height, its suffix space wider than a
                        // digit's (measured on the web shot: disc 4..8.5px into the 20px indent).
                        (None, None) => div()
                            .h(px(md.line_height))
                            .pr(sp(DISC_EXTRA))
                            .flex()
                            .items_center()
                            .child(div().size(px(4.5)).rounded_full().bg(marker_color))
                            .into_any_element(),
                    };
                    let blocks_last = item.blocks.len().saturating_sub(1);
                    let content: Vec<AnyElement> = item
                        .blocks
                        .iter()
                        .enumerate()
                        .map(|(bx, b)| {
                            let t = if i == last && bx == blocks_last { tail.clone() } else { BlockTail::default() };
                            kind_element(child_id(&id, format!("i{i}.{bx}")), b, &t, options, ink, window, cx)
                        })
                        .collect();
                    div()
                        .flex()
                        .items_start()
                        // Marker box: CSS outside markers end one space (0.28em) before the content at `pl-5`.
                        .child(div().flex_none().w(sp(20.)).pr(sp(MARKER_GAP)).flex().justify_end().child(marker))
                        .child(div().flex_1().min_w_0().flex().flex_col().gap(sp(4.)).children(content))
                        .into_any_element()
                })
                .collect();
            div().flex().flex_col().gap(sp(4.)).children(items).into_any_element()
        }
        BlockKind::Code(code) => {
            let block = fence_element(id, code, options);
            with_trailing_caret(block, tail.caret)
        }
        BlockKind::Table(table) => {
            let el = table_element(id, table, window, cx);
            with_trailing_caret(el, tail.caret)
        }
        BlockKind::Rule => div().h(px(1.)).bg(line).into_any_element(),
        BlockKind::Html(html) => {
            let mono = theme.font.mono.clone();
            div()
                .font_family(mono)
                .text_size(px(text.sm.size))
                .text_color(muted)
                .child(web_text(html.clone()))
                .into_any_element()
        }
    }
}

/// Space between a list marker and the item text (CSS outside marker suffix: one space, ~0.28em at 14px).
const MARKER_GAP: f32 = 6.;
/// The disc's extra space before the text (web disc ends 11.5px before the item text).
const DISC_EXTRA: f32 = 5.5;

fn with_trailing_caret(block: AnyElement, caret: bool) -> AnyElement {
    if !caret {
        return block;
    }
    div().flex().flex_col().child(block).child(standalone_caret()).into_any_element()
}

fn quote_child(
    id: ElementId,
    kind: &BlockKind,
    tail: &BlockTail,
    options: &BlockOptions,
    ink: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match kind {
        // Quote text is muted (the run colour would otherwise force `fg`).
        BlockKind::Paragraph(inline) => {
            let mut it = inline_theme(cx);
            it.color = cx.theme().color.fg_muted;
            let size = cx.theme().text.md.size;
            inline_element(id, inline, &it, size, tail, window, cx)
        }
        other => kind_element(id, other, tail, options, ink, window, cx),
    }
}

fn fence_element(id: ElementId, code: &CodeFence, options: &BlockOptions) -> AnyElement {
    let mut block = CodeBlock::new(id, code.code.clone()).language(code.language).live(options.streaming && !code.closed);
    if let Some(on_copy) = options.on_copy_code.clone() {
        block = block.on_copy(move |code, window, cx| on_copy(code, window, cx));
    }
    block.into_any_element()
}

/// Web inline code is `px-1` on the inset fill. Text runs have no padding, so each code span gets a `pad` (see
/// [`crate::fonts`]) on both sides, on the code fill. Returns the padded inline and the indices of the pad runs, or
/// `None` without code spans (no allocation).
fn pad_code(inline: &Inline, pad: &str) -> Option<(Inline, Vec<usize>)> {
    if !inline.runs.iter().any(|r| r.style.code) {
        return None;
    }
    let mut text = String::with_capacity(inline.text.len() + 6 * inline.runs.len());
    let mut runs = Vec::with_capacity(inline.runs.len() * 3);
    let mut pads = Vec::new();
    let push = |text: &mut String, piece: &str, run: &horizon_text::InlineRun, runs: &mut Vec<horizon_text::InlineRun>| {
        let start = text.len() as u32;
        text.push_str(piece);
        runs.push(horizon_text::InlineRun { start, end: text.len() as u32, ..run.clone() });
    };
    for (piece, run) in inline.pieces() {
        if run.style.code {
            pads.push(runs.len());
            push(&mut text, pad, run, &mut runs);
            push(&mut text, piece, run, &mut runs);
            pads.push(runs.len());
            push(&mut text, pad, run, &mut runs);
        } else {
            push(&mut text, piece, run, &mut runs);
        }
    }
    Some((Inline { text: text.into(), runs }, pads))
}

/// One inline paragraph: one `StyledText`, links clickable (`InteractiveText`), optional tail fade and caret.
pub(crate) fn inline_element(
    id: ElementId,
    inline: &Inline,
    theme: &InlineTheme,
    font_size: f32,
    tail: &BlockTail,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if inline.is_empty() && !tail.caret {
        return div().into_any_element();
    }
    // Code spans: 12px mono with 4px pads, as the web's (see `crate::fonts`).
    let code = inline.runs.iter().any(|r| r.style.code).then(|| inline_code(font_size));
    let padded = code.as_ref().and_then(|code| pad_code(inline, code.pad));
    let inline = padded.as_ref().map_or(inline, |(padded, _)| padded);
    let scaled;
    let theme = match code.as_ref().and_then(|code| code.family.clone()) {
        Some(family) => {
            register_inline_fonts(cx);
            let mut t = theme.clone();
            t.mono.family = family;
            scaled = t;
            &scaled
        }
        None => theme,
    };
    let mut runs = inline_runs(inline, theme);
    // A pad in the scaled family is its own glyph; otherwise it is a space of the prose font.
    if let Some((_, pads)) = &padded
        && code.as_ref().is_some_and(|code| code.family.is_none())
    {
        for &ix in pads {
            runs[ix].font = theme.font.clone();
        }
    }
    if tail.fade && !inline.is_empty() {
        runs = fade_tail(&inline.text, runs, font_size, window);
    }
    let styled = StyledText::new(inline.text.clone()).with_runs(runs);
    let layout = styled.layout().clone();
    let links: Vec<(std::ops::Range<usize>, SharedString)> = inline
        .runs
        .iter()
        .filter_map(|run| run.link.clone().map(|url| (run.start as usize..run.end as usize, url)))
        .collect();
    let text: AnyElement = if links.is_empty() {
        web_text(styled).into_any_element()
    } else {
        let ranges = links.iter().map(|(range, _)| range.clone()).collect();
        let urls: Vec<SharedString> = links.into_iter().map(|(_, url)| url).collect();
        let text = InteractiveText::new(id, styled).on_click(ranges, move |ix, _, cx| {
            if let Some(link) = urls.get(ix) {
                url::open_url(link, cx);
            }
        });
        web_text(text).into_any_element()
    };
    if !tail.caret {
        return text;
    }
    // The caret sits right after the last glyph (web: an inline-block `ml-0.5 h-4 w-0.5 translate-y-0.5` after the
    // text). GPUI has no inline boxes, so a canvas over the paragraph reads the laid-out text and paints the bar.
    let color = cx.theme().color.ai_2;
    let end = inline.text.len();
    let line_height = window.line_height();
    let caret = canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let Some(at) = layout.position_for_index(end) else { return };
            // Baseline-aligned 16px box in the line, then `translate-y-0.5`.
            let top = at.y + (line_height - px(CARET_H)) / 2. + px(1.);
            window.paint_quad(fill(gpui::Bounds::new(point(at.x + px(2.), top), size(px(CARET_W), px(CARET_H))), color));
        },
    )
    .absolute()
    .inset_0();
    // Keep the caret's 4px (`ml-0.5` + bar) inside the paragraph box so a line ending at the edge does not clip it.
    div().relative().pr(sp(4.)).child(text).child(caret).into_any_element()
}

/// Web `hz-stream-tail`: the last `3.5em` of the text fade to transparent. GPUI has no masks: each glyph in that
/// stretch gets its own run with the colour's alpha scaled by its distance from the end (measured on the shaped
/// tail).
fn fade_tail(text: &SharedString, runs: Vec<TextRun>, font_size: f32, window: &mut Window) -> Vec<TextRun> {
    let fade_w = TAIL_EM * font_size;
    // The tail chars: walk back at most 24 chars (enough for 3.5em at any weight).
    let start = text.char_indices().rev().take(24).last().map_or(0, |(ix, _)| ix);
    let tail_text: SharedString = text[start..].to_string().into();
    let tail_runs = slice_runs(&runs, start, text.len());
    let line = window.text_system().shape_line(tail_text.clone(), px(font_size), &tail_runs, None);
    let width = f32::from(line.width);
    // Alpha per char of the tail (1 outside the fade).
    let mut alphas: Vec<(usize, usize, f32)> = Vec::new();
    for (ix, ch) in tail_text.char_indices() {
        let end = ix + ch.len_utf8();
        let centre = (f32::from(line.x_for_index(ix)) + f32::from(line.x_for_index(end))) / 2.;
        let from_end = width - centre;
        if from_end < fade_w {
            alphas.push((start + ix, start + end, (from_end / fade_w).clamp(0., 1.)));
        }
    }
    if alphas.is_empty() {
        return runs;
    }
    let fade_start = alphas[0].0;
    let mut out = slice_runs(&runs, 0, fade_start);
    for (s, e, alpha) in alphas {
        for mut run in slice_runs(&runs, s, e) {
            run.color = scale_alpha(run.color, alpha);
            if let Some(bg) = run.background_color.as_mut() {
                *bg = scale_alpha(*bg, alpha);
            }
            out.push(run);
        }
    }
    out
}

fn scale_alpha(color: Hsla, alpha: f32) -> Hsla {
    Hsla { a: color.a * alpha, ..color }
}

/// The runs covering bytes `start..end` (split at the edges).
fn slice_runs(runs: &[TextRun], start: usize, end: usize) -> Vec<TextRun> {
    let mut out = Vec::new();
    let mut at = 0;
    for run in runs {
        let (s, e) = (at, at + run.len);
        at = e;
        let (cs, ce) = (s.max(start), e.min(end));
        if cs < ce {
            out.push(TextRun { len: ce - cs, ..run.clone() });
        }
    }
    out
}

/// Web table: `rounded-hz-card bg-hz-inset`, `w-full` with automatic column widths. HTML's auto layout gives each
/// column its max-content width and shares the extra space in proportion to it: here each column is a flex item
/// with that width as both basis and grow factor.
fn table_element(id: ElementId, table: &Table, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let (inset, line, fg, muted, radius, base) =
        (theme.color.inset, theme.color.line, theme.color.fg, theme.color.fg_muted, theme.radius.card, theme.text.base);
    let it = inline_theme(cx);
    let mut head_theme = it.clone();
    head_theme.font.weight = FontWeight::SEMIBOLD;
    head_theme.color = fg;
    let mut cell_theme = it;
    cell_theme.color = muted;
    let cols = table.head.len().max(table.rows.iter().map(Vec::len).max().unwrap_or(0));
    let empty = Inline::default();
    fn pick<'a>(table: &'a Table, empty: &'a Inline, row: Option<&'a Vec<Inline>>, col: usize) -> &'a Inline {
        match row {
            None => table.head.get(col).unwrap_or(empty),
            Some(row) => row.get(col).unwrap_or(empty),
        }
    }
    let cell_at = |row: Option<&Vec<Inline>>, col: usize| -> Inline { pick(table, &empty, row, col).clone() };
    // Column max-content widths (+ the cells' 24px padding).
    let mut widths = vec![0f32; cols];
    let font_size = px(base.size);
    for (col, width) in widths.iter_mut().enumerate() {
        for (row, th) in std::iter::once((None, &head_theme)).chain(table.rows.iter().map(|r| (Some(r), &cell_theme))) {
            let inline = cell_at(row, col);
            if inline.is_empty() {
                continue;
            }
            let runs = inline_runs(&inline, th);
            let w = f32::from(window.text_system().shape_line(inline.text.clone(), font_size, &runs, None).width);
            *width = width.max(w);
        }
    }
    let widths: Vec<f32> = widths.into_iter().map(|w| w + 24.).collect();
    let align = |i: usize| table.align.get(i).copied().unwrap_or_default();
    let cell = |inline: &Inline, col: usize, theme: &InlineTheme| {
        let w = widths[col];
        div()
            .flex_basis(px(w))
            .flex_grow(w)
            .flex_shrink(1.)
            .min_w_0()
            .px(sp(12.))
            .py(sp(6.))
            .flex()
            .when(align(col) == TableAlign::Center, |d| d.justify_center())
            .when(align(col) == TableAlign::Right, |d| d.justify_end())
            .child(if inline.is_empty() {
                div().into_any_element()
            } else {
                web_text(StyledText::new(inline.text.clone()).with_runs(inline_runs(inline, theme))).into_any_element()
            })
    };
    let row_el = |row: Option<&Vec<Inline>>, theme: &InlineTheme, rule: bool| {
        let mut r = div().flex();
        for col in 0..cols {
            r = r.child(cell(&cell_at(row, col), col, theme));
        }
        if rule { r.shadow(vec![hairline(Edge::Top, line)]) } else { r }
    };
    div()
        .id(id)
        .rounded(px(radius))
        .bg(inset)
        .overflow_hidden()
        .text_size(font_size)
        .line_height(px(base.line_height))
        .text_color(fg)
        .child(row_el(None, &head_theme, false))
        .children(table.rows.iter().map(|row| row_el(Some(row), &cell_theme, true)))
        .into_any_element()
}
