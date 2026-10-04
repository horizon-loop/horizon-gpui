//! The streaming-markdown demo: a [`MarkdownDoc`] fed a few characters per tick behind a Play toggle, rendered as a
//! `list()` of blocks that follows the tail. Only appended text is re-parsed (the doc's tail), only changed blocks
//! are spliced into the list, finished code fences come from the content cache. Paused: no timer, no frames.

use super::samples::ANSWER;
use gpui::{
    AnyElement, App, Context, Div, FollowMode, FontWeight, IntoElement, ListAlignment, ListState, ParentElement,
    Render, SharedString, StyledText, Styled, Task, Window, div, font, list, prelude::FluentBuilder, px,
};
use horizon_core::prelude::*;
use horizon_text::{
    TableAlign, BlockKind, CodeFence, Inline, InlineTheme, MarkdownDoc, Table, highlight, inline_runs, styled_code,
    styled_code_from_lines,
};
use std::time::{Duration, Instant};

/// Web `useStream`: two characters per 16 ms tick (we tick at 16 ms and append three, ~190 chars/s).
const CHARS_PER_TICK: usize = 3;
const TICK: Duration = Duration::from_millis(16);
/// Pause on the finished answer before streaming it again.
const HOLD: Duration = Duration::from_millis(1500);

pub struct StreamDemo {
    doc: MarkdownDoc,
    shown: usize,
    playing: bool,
    list: ListState,
    task: Option<Task<()>>,
    /// Appends so far and their total parse time (for the stats line).
    appends: u32,
    parse_time: Duration,
    last_parse: Duration,
}

impl StreamDemo {
    pub fn new(play: bool, cx: &mut Context<Self>) -> Self {
        let doc = MarkdownDoc::parse(ANSWER);
        let list = ListState::new(doc.blocks().len(), ListAlignment::Top, px(200.));
        let mut this = StreamDemo {
            doc,
            shown: ANSWER.len(),
            playing: false,
            list,
            task: None,
            appends: 0,
            parse_time: Duration::ZERO,
            last_parse: Duration::ZERO,
        };
        if play {
            this.set_playing(true, cx);
        }
        this
    }

    fn set_playing(&mut self, playing: bool, cx: &mut Context<Self>) {
        self.playing = playing;
        self.task = None;
        if !playing {
            // Show the whole answer at rest.
            self.finish_now();
            cx.notify();
            return;
        }
        if horizon_core::motion::reduced(cx) {
            // Reduced motion: no stream, the finished answer.
            self.playing = false;
            self.finish_now();
            cx.notify();
            return;
        }
        self.restart();
        self.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let Ok(done) = this.update(cx, |this, cx| this.tick(cx)) else { return };
                if done {
                    cx.background_executor().timer(HOLD).await;
                    if this.update(cx, |this, cx| {
                        this.restart();
                        cx.notify();
                    })
                    .is_err()
                    {
                        return;
                    }
                }
            }
        }));
        cx.notify();
    }

    fn restart(&mut self) {
        self.doc = MarkdownDoc::streaming("");
        self.shown = 0;
        self.appends = 0;
        self.parse_time = Duration::ZERO;
        self.list.reset(0);
        self.list.set_follow_mode(FollowMode::Tail);
    }

    fn finish_now(&mut self) {
        if self.shown < ANSWER.len() || self.doc.is_streaming() {
            self.doc = MarkdownDoc::parse(ANSWER);
            self.shown = ANSWER.len();
            self.list.reset(self.doc.blocks().len());
        }
        self.list.set_follow_mode(FollowMode::Normal);
    }

    /// Appends the next characters; returns whether the answer is complete.
    fn tick(&mut self, cx: &mut Context<Self>) -> bool {
        let mut end = (self.shown + CHARS_PER_TICK).min(ANSWER.len());
        while !ANSWER.is_char_boundary(end) {
            end += 1;
        }
        let started = Instant::now();
        let splice = self.doc.append(&ANSWER[self.shown..end]);
        self.shown = end;
        let done = end == ANSWER.len();
        // Splices apply in order, each to the list as the one before left it.
        let finish = if done { self.doc.finish() } else { Default::default() };
        self.last_parse = started.elapsed();
        self.parse_time += self.last_parse;
        self.appends += 1;
        for splice in [splice, finish] {
            if !splice.is_empty() {
                self.list.splice(splice.old_range(), splice.inserted);
            }
        }
        cx.notify();
        done
    }

    fn render_block(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.doc.blocks().get(ix) else { return div().into_any_element() };
        let last = ix + 1 == self.doc.blocks().len();
        let kind = block.kind.clone();
        div()
            .pb(px(if last { 4. } else { 12. }))
            .child(block_element(&kind, window, cx))
            .into_any_element()
    }
}

impl Render for StreamDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, inset, radius) = (theme.color.fg_muted, theme.color.inset, theme.radius.card);
        let playing = self.playing;
        let toggle = Button::new("stream-play", if playing { "Pause" } else { "Play" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                let next = !this.playing;
                this.set_playing(next, cx);
            }));
        let (full, tail) = self.doc.parse_counts();
        let stats = format!(
            "{} / {} chars · {} blocks ({} stable) · {} tail parses, {} full · last append {:.0} µs, mean {:.0} µs",
            self.shown,
            ANSWER.len(),
            self.doc.blocks().len(),
            self.doc.stable_len(),
            tail,
            full,
            self.last_parse.as_secs_f64() * 1e6,
            if self.appends == 0 { 0. } else { self.parse_time.as_secs_f64() * 1e6 / self.appends as f64 },
        );
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(toggle)
                    .child(Text::new(stats).size(TextSize::Xs).color(muted).truncate()),
            )
            .child(
                div().flex_1().min_h_0().rounded(px(radius)).bg(inset).p(px(16.)).child(
                    list(self.list.clone(), cx.processor(|this, ix, window, cx| this.render_block(ix, window, cx)))
                        .size_full(),
                ),
            )
    }
}

// --- block rendering (what chat's Markdown will do) -----------------------------------------------------------------

fn inline_theme(cx: &App) -> InlineTheme {
    let theme = cx.theme();
    InlineTheme::new(theme.font.sans.clone(), theme.font.mono.clone(), &theme.color)
}

fn inline_text(inline: &Inline, theme: &InlineTheme) -> AnyElement {
    if inline.is_empty() {
        return div().into_any_element();
    }
    StyledText::new(inline.text.clone()).with_runs(inline_runs(inline, theme)).into_any_element()
}

/// One block: web Markdown sizes (body `text-hz-md`, headings xl / lg / md / base).
pub fn block_element(kind: &BlockKind, window: &mut Window, cx: &mut App) -> AnyElement {
    let theme = cx.theme();
    let (fg, muted, subtle, line_strong) =
        (theme.color.fg, theme.color.fg_muted, theme.color.fg_subtle, theme.color.line_strong);
    let md = theme.text.md;
    let body = |inline: &Inline, cx: &App| {
        let it = inline_theme(cx);
        div().text_size(px(md.size)).line_height(px(md.line_height)).text_color(fg).child(inline_text(inline, &it))
    };
    match kind {
        BlockKind::Paragraph(inline) => body(inline, cx).into_any_element(),
        BlockKind::Heading { level, text } => {
            let step = match level {
                1 => theme.text.xl,
                2 => theme.text.lg,
                3 | 4 => theme.text.md,
                _ => theme.text.base,
            };
            let mut it = inline_theme(cx);
            it.font.weight = FontWeight::SEMIBOLD;
            div()
                .text_size(px(step.size))
                .line_height(px(step.line_height))
                .child(inline_text(text, &it))
                .into_any_element()
        }
        BlockKind::Quote(children) => div()
            .border_l_2()
            .border_color(line_strong)
            .pl(px(12.))
            .text_color(muted)
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(children.iter().map(|child| quote_child(child, window, cx)))
            .into_any_element(),
        BlockKind::List(list) => {
            let marker_color = if list.start.is_some() { muted } else { subtle };
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(list.items.iter().enumerate().map(|(i, item)| {
                    let marker: SharedString = match (list.start, item.task) {
                        (_, Some(true)) => "☑".into(),
                        (_, Some(false)) => "☐".into(),
                        (Some(n), None) => format!("{}.", n + i as u64).into(),
                        (None, None) => "•".into(),
                    };
                    div()
                        .flex()
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(md.size))
                        .line_height(px(md.line_height))
                        .child(div().w(px(14.)).flex_none().text_color(marker_color).child(marker))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .children(item.blocks.iter().map(|b| block_element(b, window, cx))),
                        )
                }))
                .into_any_element()
        }
        BlockKind::Code(code) => code_block(code, cx).into_any_element(),
        BlockKind::Table(table) => table_element(table, cx).into_any_element(),
        BlockKind::Rule => div().h(px(1.)).bg(theme.color.line).into_any_element(),
        BlockKind::Html(html) => div()
            .font_family(theme.font.mono.clone())
            .text_size(px(theme.text.sm.size))
            .text_color(muted)
            .child(html.clone())
            .into_any_element(),
    }
}

fn quote_child(kind: &BlockKind, window: &mut Window, cx: &mut App) -> AnyElement {
    match kind {
        // Quote text is muted (the run colour would otherwise force `fg`).
        BlockKind::Paragraph(inline) => {
            let mut it = inline_theme(cx);
            it.color = cx.theme().color.fg_muted;
            let md = cx.theme().text.md;
            div()
                .text_size(px(md.size))
                .line_height(px(md.line_height))
                .child(inline_text(inline, &it))
                .into_any_element()
        }
        other => block_element(other, window, cx),
    }
}

/// Web CodeBlock: inset card, a panel header with the language, mono `sm` / 20 px lines. A finished fence comes from
/// the content cache; a fence still streaming is highlighted directly (every tick is new content).
pub fn code_block(code: &CodeFence, cx: &mut App) -> Div {
    let theme = cx.theme();
    let (inset, panel, subtle, radius, sm) =
        (theme.color.inset, theme.color.panel, theme.color.fg_subtle, theme.radius.card, theme.text.sm);
    let mono_family = theme.font.mono.clone();
    let mono = font(mono_family.clone());
    let label: SharedString =
        if code.info.is_empty() { code.language.name().into() } else { code.info.split_whitespace().next().unwrap_or("").to_owned().into() };
    let styled = if code.closed {
        styled_code(&code.code, code.language, &mono, cx)
    } else {
        std::sync::Arc::new(styled_code_from_lines(&highlight(&code.code, code.language), &mono, &cx.theme().color))
    };
    div()
        .flex()
        .flex_col()
        .rounded(px(radius))
        .bg(inset)
        .overflow_hidden()
        .child(
            div()
                .h(px(32.))
                .flex()
                .items_center()
                .px(px(12.))
                .bg(panel)
                .child(Text::new(label).caps().size(TextSize::Xs).color(subtle)),
        )
        .child(
            div()
                .py(px(10.))
                .px(px(12.))
                .font_family(mono_family)
                .text_size(px(sm.size))
                .line_height(px(20.))
                .whitespace_nowrap()
                .child(StyledText::new(styled.text.clone()).with_runs(styled.runs.clone())),
        )
}

fn table_element(table: &Table, cx: &mut App) -> Div {
    let theme = cx.theme();
    let (inset, line, fg, muted, radius, base) =
        (theme.color.inset, theme.color.line, theme.color.fg, theme.color.fg_muted, theme.radius.card, theme.text.base);
    let it = inline_theme(cx);
    let mut head_theme = it.clone();
    head_theme.font.weight = FontWeight::SEMIBOLD;
    let mut cell_theme = it;
    cell_theme.color = muted;
    let cell = |inline: &Inline, align: TableAlign, theme: &InlineTheme| {
        div()
            .flex_1()
            .min_w_0()
            .px(px(12.))
            .py(px(6.))
            .flex()
            .when(align == TableAlign::Center, |d| d.justify_center())
            .when(align == TableAlign::Right, |d| d.justify_end())
            .child(inline_text(inline, theme))
    };
    let align = |i: usize| table.align.get(i).copied().unwrap_or_default();
    div()
        .rounded(px(radius))
        .bg(inset)
        .overflow_hidden()
        .text_size(px(base.size))
        .line_height(px(base.line_height))
        .text_color(fg)
        .child(div().flex().children(table.head.iter().enumerate().map(|(i, h)| cell(h, align(i), &head_theme))))
        .children(table.rows.iter().map(|row| {
            div().flex().border_t_1().border_color(line).children(
                (0..table.head.len()).map(|i| cell(row.get(i).unwrap_or(&Inline::default()), align(i), &cell_theme)),
            )
        }))
}
