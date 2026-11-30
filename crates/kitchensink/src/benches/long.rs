//! Scene `long`: a ~6,000 px page shaped like the GPUIX gallery's "AI agents" section
//! (`horizon-ui-gpuix/playground/sections/AiAgents.tsx`): twelve titled blocks of card grids, list cards, prose,
//! tags and a runs table (`data_long::page`). Nothing animates, so idle draws no frames.
//!
//! Architecture, picked with `KS_LONG` so `measure` can compare:
//! - `rows` (default): a `list()` whose rows are the page's natural pieces: a block's title, each row of a card grid,
//!   each paragraph, each side-by-side group of list cards, the table. No row is taller than one card, so the
//!   content entering the overdraw per scroll frame (built, laid out and shaped for the first time) stays small.
//! - `blocks`: a `list()` with one row per block (some 400-1,000 px tall). Only blocks near the viewport are built,
//!   but a whole block enters at once.
//! - `scroll`: one `overflow_y_scroll` div holding every block: the whole page is built and laid out each frame.
//!
//! Cards come from the kit `KS_CARDS` picks (`data::KIT`): `horizon` components or plain divs.

use super::data::{KIT, Kit};
use super::data_long::{self, Block, Body, Glyph, GridCard, ListCard, ListRow, Run};
use gpui::{
    AnyElement, AnyView, App, AppContext, BoxShadow, Context, Div, FontWeight, Hsla, IntoElement, ListAlignment,
    ListState, ParentElement, Render, SharedString, Styled, Window, div, list, prelude::*, px, relative,
};
use horizon_core::prelude::{Card, CardPadding, CatColor, Icon, IconName, Tag, Text, TextSize};
use horizon_core::{ActiveTheme, Theme};

const PAGE_PAD_X: f32 = 32.;
const BLOCK_GAP: f32 = 36.;
const OVERDRAW: f32 = 400.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Rows,
    Blocks,
    Scroll,
}

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    let layout = match std::env::var("KS_LONG").as_deref() {
        Ok("blocks") => Layout::Blocks,
        Ok("scroll") => Layout::Scroll,
        Ok("rows") | Err(_) => Layout::Rows,
        Ok(other) => panic!("KS_LONG: unknown layout `{other}` (rows, blocks, scroll)"),
    };
    cx.new(|_| Long::new(layout)).into()
}

/// One list row of the `rows` layout (`Block` in `blocks` and `scroll`).
#[derive(Clone, Copy)]
enum Piece {
    Header,
    /// A whole block.
    Block(usize),
    Title(usize),
    /// (block, grid row)
    GridRow(usize, usize),
    /// (block, paragraph)
    Paragraph(usize, usize),
    /// The prose block's tags.
    Tags(usize),
    /// (block, line) of the block's list cards (`card_group_line`).
    CardLine(usize, usize),
    /// (block, line) of the runs table card (`table_card_line`).
    TableLine(usize, usize),
}

struct Long {
    blocks: Vec<Block>,
    layout: Layout,
    pieces: Vec<Piece>,
    list: ListState,
}

impl Long {
    fn new(layout: Layout) -> Self {
        let blocks = data_long::page();
        let mut pieces = vec![Piece::Header];
        for (b, block) in blocks.iter().enumerate() {
            if layout != Layout::Rows {
                pieces.push(Piece::Block(b));
                continue;
            }
            pieces.push(Piece::Title(b));
            let lines = |cards: &[&ListCard]| cards.iter().map(|card| card.rows.len() + 2).max().unwrap_or(0);
            match &block.body {
                Body::Grid { columns, cards } => {
                    pieces.extend((0..cards.len().div_ceil(*columns)).map(|row| Piece::GridRow(b, row)))
                }
                Body::Prose { paragraphs, code, .. } => {
                    pieces.extend((0..paragraphs.len()).map(|p| Piece::Paragraph(b, p)));
                    pieces.push(Piece::Tags(b));
                    pieces.extend((0..lines(&[code])).map(|line| Piece::CardLine(b, line)));
                }
                Body::Lists(cards) => {
                    let cards: Vec<_> = cards.iter().collect();
                    pieces.extend((0..lines(&cards)).map(|line| Piece::CardLine(b, line)));
                }
                Body::Table(runs) => pieces.extend((0..runs.len() + 3).map(|line| Piece::TableLine(b, line))),
            }
        }
        let list = ListState::new(pieces.len(), ListAlignment::Top, px(OVERDRAW));
        Long { blocks, layout, pieces, list }
    }

    fn row(&self, ix: usize, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let (top, body) = match self.pieces[ix] {
            Piece::Header => (28., page_header(theme).into_any_element()),
            Piece::Block(b) => (BLOCK_GAP, block(&self.blocks[b], b, theme).into_any_element()),
            Piece::Title(b) => (BLOCK_GAP, block_title(&self.blocks[b], theme).into_any_element()),
            Piece::GridRow(b, row) => {
                let Body::Grid { columns, cards } = &self.blocks[b].body else { unreachable!() };
                (if row == 0 { 10. } else { 16. }, grid_row(*columns, cards, b, row, theme).into_any_element())
            }
            Piece::Paragraph(b, p) => {
                let Body::Prose { paragraphs, .. } = &self.blocks[b].body else { unreachable!() };
                (if p == 0 { 10. } else { 12. }, paragraph(&paragraphs[p], theme).into_any_element())
            }
            Piece::Tags(b) => {
                let Body::Prose { tags, .. } = &self.blocks[b].body else { unreachable!() };
                (12., tag_wrap(tags, theme).into_any_element())
            }
            Piece::CardLine(b, line) => {
                let row = match &self.blocks[b].body {
                    Body::Lists(cards) => {
                        let cards: Vec<_> = cards.iter().collect();
                        card_group_line(&cards, None, b, line, theme).into_any_element()
                    }
                    Body::Prose { code, .. } => card_group_line(&[code], Some(CODE_W), b, line, theme).into_any_element(),
                    _ => unreachable!(),
                };
                let top = match (line, &self.blocks[b].body) {
                    (0, Body::Prose { .. }) => 12.,
                    (0, _) => 10.,
                    _ => 0.,
                };
                (top, row)
            }
            Piece::TableLine(b, line) => {
                let Body::Table(runs) = &self.blocks[b].body else { unreachable!() };
                (if line == 0 { 10. } else { 0. }, table_card_line(runs, b, line, theme).into_any_element())
            }
        };
        div().px(px(PAGE_PAD_X)).pt(px(top)).child(body).into_any_element()
    }
}

impl Render for Long {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.layout {
            Layout::Rows | Layout::Blocks => {
                list(self.list.clone(), cx.processor(|this: &mut Self, ix, _, cx| this.row(ix, cx)))
                    .size_full()
                    .into_any_element()
            }
            Layout::Scroll => div()
                .id("long-page")
                .size_full()
                .overflow_y_scroll()
                .children((0..self.pieces.len()).map(|ix| self.row(ix, cx)))
                .child(div().h(px(BLOCK_GAP)))
                .into_any_element(),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Page chrome.

fn page_header(theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(Text::new("AI agents").size(TextSize::Xxl).weight(FontWeight::SEMIBOLD))
        .child(
            Text::new(
                "Agent status, live views, plans, permissions, sessions, context, diffs, suggestions, decisions, \
                 workflows and insights, composed from HorizonUI cards, tags and text.",
            )
            .color(c.fg_muted),
        )
}

/// Web `Block`: title + hint row, then the body.
fn block(block: &Block, index: usize, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(block_title(block, theme))
        .child(block_body(block, index, theme))
}

fn block_title(block: &Block, theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_end()
        .gap(px(8.))
        .child(Text::new(block.title).size(TextSize::Md).weight(FontWeight::SEMIBOLD))
        .child(Text::new(block.hint).size(TextSize::Sm).color(theme.color.fg_subtle))
}

/// A block's body as whole cards (`blocks` and `scroll` layouts).
fn block_body(block: &Block, index: usize, theme: &Theme) -> AnyElement {
    match &block.body {
        Body::Grid { columns, cards } => div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .children((0..cards.len().div_ceil(*columns)).map(|row| grid_row(*columns, cards, index, row, theme)))
            .into_any_element(),
        Body::Lists(cards) => lists(cards, index, theme).into_any_element(),
        Body::Prose { paragraphs, tags, code } => div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(paragraphs.iter().map(|p| paragraph(p, theme)))
            .child(tag_wrap(tags, theme))
            .child(div().w(px(CODE_W)).child(list_card(code, ("code", index), theme)))
            .into_any_element(),
        Body::Table(runs) => table(runs, index, theme).into_any_element(),
    }
}

/// One row of a card grid: `columns` equal flex-1 cells (the last row keeps the same cell width).
fn grid_row(columns: usize, cards: &[GridCard], block: usize, row: usize, theme: &Theme) -> impl IntoElement {
    let chunk = &cards[row * columns..((row + 1) * columns).min(cards.len())];
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(16.))
        .children(chunk.iter().enumerate().map(|(i, card)| {
            div().flex_1().min_w_0().child(grid_card(card, ("grid", block * 100 + row * columns + i), theme))
        }))
        .children((chunk.len()..columns).map(|_| div().flex_1()))
}

fn paragraph(text: &SharedString, theme: &Theme) -> impl IntoElement {
    div().max_w(px(760.)).child(Text::new(text.clone()).color(theme.color.fg_muted))
}

fn tag_wrap(tags: &[(&'static str, u8)], theme: &Theme) -> impl IntoElement {
    div().flex().flex_row().flex_wrap().gap(px(8.)).children(tags.iter().map(|t| tag(*t, theme)))
}

/// Width of the prose block's code card.
const CODE_W: f32 = 560.;

fn lists(cards: &[ListCard], block: usize, theme: &Theme) -> impl IntoElement {
    div().flex().flex_row().items_start().gap(px(16.)).children(
        cards
            .iter()
            .enumerate()
            .map(|(i, card)| div().flex_1().min_w_0().child(list_card(card, ("list", block * 100 + i), theme))),
    )
}

const STATUS: [&str; 4] = ["Running", "Waiting for you", "Failed", "Passed"];

fn table(runs: &[Run], block: usize, theme: &Theme) -> AnyElement {
    card(("runs", block), Some(TABLE_HEADER), false, theme).child(
        div().flex().flex_col().child(table_head(theme)).children(runs.iter().map(|run| table_row(run, theme))),
    )
}

const TABLE_HEADER: (SharedString, SharedString) =
    (SharedString::new_static("Runs"), SharedString::new_static("Last 24 hours"));

fn table_cell(w: Option<f32>, right: bool) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .min_w_0()
        .map(|this| match w {
            Some(w) => this.w(px(w)).flex_none(),
            None => this.flex_1(),
        })
        .when(right, Div::justify_end)
}

fn table_line(height: f32, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.))
        .h(px(height))
        .px(px(8.))
        .border_b_1()
        .border_color(theme.color.line)
}

fn table_head(theme: &Theme) -> impl IntoElement {
    let caps = |label: &'static str| Text::new(label).size(TextSize::Xs).caps().color(theme.color.fg_subtle);
    table_line(28., theme)
        .child(table_cell(None, false).child(caps("Run")))
        .child(table_cell(Some(130.), false).child(caps("Status")))
        .child(table_cell(Some(80.), true).child(caps("Duration")))
        .child(table_cell(Some(170.), false).child(caps("Owner")))
        .child(table_cell(Some(60.), true).child(caps("Cost")))
}

fn table_row(run: &Run, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let (bg, fg) = match run.status {
        0 => (c.accent_tint, c.accent_fg),
        1 => (c.warning_tint, c.warning_fg),
        2 => (c.danger_tint, c.danger_fg),
        _ => (c.success_tint, c.success_fg),
    };
    table_line(32., theme)
        .child(table_cell(None, false).child(Text::new(run.name.clone()).truncate()))
        .child(
            table_cell(Some(130.), false).child(
                div()
                    .px(px(8.))
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .bg(bg)
                    .child(Text::new(STATUS[run.status as usize]).size(TextSize::Xs).color(fg)),
            ),
        )
        .child(table_cell(Some(80.), true).child(Text::new(run.duration.clone()).size(TextSize::Sm).mono()))
        .child(
            table_cell(Some(170.), false)
                .child(div().size(px(20.)).flex_none().rounded_full().bg(c.hover_2))
                .child(Text::new(run.owner).truncate()),
        )
        .child(table_cell(Some(60.), true).child(Text::new(run.cost.clone()).size(TextSize::Sm).mono()))
}

// ---------------------------------------------------------------------------------------------------------------
// Cards, in the selected kit.

/// A card shell: `horizon` Card, or a plain div with the same padding, radius, fill and elevation-1 shadows.
fn card(
    id: impl Into<gpui::ElementId>,
    header: Option<(SharedString, SharedString)>,
    interactive: bool,
    theme: &Theme,
) -> AnyCard {
    match *KIT {
        Kit::Horizon => {
            let mut card = Card::new(id).padding(CardPadding::Sm).interactive(interactive);
            if let Some((title, description)) = header {
                card = card.title(title).description(description);
            }
            AnyCard::Horizon(card)
        }
        Kit::Plain => {
            let c = &theme.color;
            let hover = shadows(theme, 2);
            let base = div()
                .id(id)
                .flex()
                .flex_col()
                .gap(px(12.))
                // 12 px padding inside a 1 px border (GPUI borders take layout), so content sits where the Card's does.
                .p(px(11.))
                .rounded(px(theme.radius.card))
                .bg(c.surface)
                .border_1()
                .border_color(c.line_soft)
                .shadow(shadows(theme, 1))
                .when(interactive, |this| this.cursor_pointer().hover(move |style| style.shadow(hover)))
                .when_some(header, |this, header| this.child(card_header(header, theme)));
            AnyCard::Plain(base)
        }
    }
}

/// Either kit's card, so call sites add children once.
// A short-lived builder value: boxing the card would add an allocation per card to the bench it measures.
#[allow(clippy::large_enum_variant)]
enum AnyCard {
    Horizon(Card),
    Plain(gpui::Stateful<Div>),
}

impl AnyCard {
    fn child(self, child: impl IntoElement) -> AnyElement {
        match self {
            AnyCard::Horizon(card) => card.child(child).into_any_element(),
            AnyCard::Plain(div) => div.child(child).into_any_element(),
        }
    }
}

fn shadows(theme: &Theme, level: usize) -> Vec<BoxShadow> {
    let depth = &theme.depth.elevation[level];
    depth.shadow.iter().chain(depth.tight.iter()).cloned().collect()
}

fn tag((label, cat): (&'static str, u8), theme: &Theme) -> AnyElement {
    match *KIT {
        Kit::Horizon => Tag::new(label).cat(CatColor::ALL[cat as usize - 1]).into_any_element(),
        Kit::Plain => {
            let c = &theme.color;
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .h(px(22.))
                .px(px(10.))
                .rounded_full()
                .bg(c.hover_2)
                .text_size(px(theme.text.sm.size))
                .line_height(px(theme.text.sm.line_height))
                .text_color(c.fg_muted)
                .child(div().size(px(6.)).rounded_full().bg(cat_color(theme, cat)))
                .child(label)
                .into_any_element()
        }
    }
}

fn cat_color(theme: &Theme, cat: u8) -> Hsla {
    let c = &theme.color;
    [c.cat_1, c.cat_2, c.cat_3, c.cat_4, c.cat_5, c.cat_6, c.cat_7, c.cat_8][cat as usize - 1]
}

/// A 14 px glyph: a lucide icon (`horizon`) or a small rounded square (`plain`).
fn glyph(glyph: Glyph, color: Hsla) -> AnyElement {
    let icon = match glyph {
        Glyph::Check => IconName::Check,
        Glyph::Circle => IconName::Circle,
        Glyph::Alert => IconName::Error,
        Glyph::Sparkles => IconName::Sparkles,
        Glyph::Branch => IconName::GitBranch,
        Glyph::Clip => IconName::Paperclip,
        Glyph::Calendar => IconName::Calendar,
        Glyph::List => IconName::ListChecks,
        Glyph::Plus => IconName::Plus,
        Glyph::Minus => IconName::Close,
    };
    match *KIT {
        Kit::Horizon => Icon::new(icon).size(px(14.)).color(color).into_any_element(),
        Kit::Plain => div().size(px(10.)).m(px(2.)).flex_none().rounded(px(3.)).border_1().border_color(color).into_any_element(),
    }
}

fn glyph_color(glyph: Glyph, theme: &Theme) -> Hsla {
    let c = &theme.color;
    match glyph {
        Glyph::Check | Glyph::Plus => c.success_fg,
        Glyph::Alert | Glyph::Minus => c.danger_fg,
        Glyph::Sparkles => c.accent_fg,
        _ => c.fg_subtle,
    }
}

fn grid_card(data: &GridCard, id: (&'static str, usize), theme: &Theme) -> AnyElement {
    let c = &theme.color;
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.))
                .child(div().size(px(32.)).flex_none().rounded_full().bg(c.hover_2).flex().items_center().justify_center().child(glyph(Glyph::Sparkles, c.accent_fg)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(Text::new(data.title.clone()).weight(FontWeight::MEDIUM).truncate())
                        .child(Text::new(data.description.clone()).size(TextSize::Sm).color(c.fg_muted).truncate()),
                ),
        )
        .when_some(data.paragraph.clone(), |this, p| this.child(Text::new(p).size(TextSize::Sm).color(c.fg_muted)))
        .when(!data.tags.is_empty(), |this| {
            this.child(div().flex().flex_row().flex_wrap().gap(px(6.)).children(data.tags.iter().map(|t| tag(*t, theme))))
        })
        .child(div().flex().flex_row().flex_wrap().gap_x(px(12.)).gap_y(px(4.)).children(data.meta.iter().map(
            |(g, text)| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.))
                    .child(glyph(*g, c.fg_subtle))
                    .child(Text::new(text.clone()).size(TextSize::Xs).color(c.fg_subtle))
            },
        )));
    card(id, None, data.interactive, theme).child(body)
}

fn list_card(data: &ListCard, id: (&'static str, usize), theme: &Theme) -> AnyElement {
    card(id, Some((data.title.clone(), data.description.clone())), false, theme)
        .child(div().flex().flex_col().w(relative(1.)).children(data.rows.iter().map(|row| list_line(data, row, theme))))
}

fn list_line(data: &ListCard, row: &ListRow, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let text = Text::new(row.text.clone()).size(TextSize::Sm).truncate();
    let text = if data.mono { text.mono() } else { text };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .h(px(28.))
        .px(px(6.))
        .rounded(px(theme.radius.chip))
        .when(data.mono && row.glyph == Glyph::Plus, |this| this.bg(c.success_tint))
        .when(data.mono && row.glyph == Glyph::Minus, |this| this.bg(c.danger_tint))
        .child(glyph(row.glyph, glyph_color(row.glyph, theme)))
        .child(div().flex_1().min_w_0().child(text))
        .when_some(row.trailing.clone(), |this, t| this.child(Text::new(t).size(TextSize::Xs).mono().color(c.fg_subtle)))
}

/// The title and description a Card draws above its children (web Card header).
fn card_header((title, description): (SharedString, SharedString), theme: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .child(Text::new(title).size(TextSize::Md).weight(FontWeight::SEMIBOLD).truncate())
        .child(Text::new(description).size(TextSize::Sm).color(theme.color.fg_muted).truncate())
}

// ---------------------------------------------------------------------------------------------------------------
// Sliced cards (`rows` layout). A tall card would enter the list as one row, and the frame it first appears in pays
// for building, laying out and shaping all of its text at once (GPUI's line layout cache only keeps the previous
// frame's lines, so a row is reshaped every time it scrolls back into view). Instead each line of the card is its own
// list row, and each row paints its slice of the card: the same Card, laid behind the row's content and clipped to
// the row, with the edges that belong to other rows pushed outside the clip.

/// Card padding (`CardPadding::Sm`) and the gap between a card's header and its children.
const CARD_PAD: f32 = 12.;
/// Room around a slice's clip for the card's ring and elevation-1 drop shadows.
const SHADOW_ROOM: f32 = 10.;
/// How far a card edge that belongs to another row is pushed outside the clip (more than radius + ring).
const SLICE_OVER: f32 = 24.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slice {
    Top,
    Middle,
    Bottom,
}

/// A cell drawing `slice` of a card behind `content`. Rows holding slices must not stretch their cells
/// (`items_start`), so a slice's card part is exactly its content's height.
fn sliced(id: (&'static str, usize), slice: Slice, content: impl IntoElement, theme: &Theme) -> Div {
    let (top, bottom) = (slice == Slice::Top, slice == Slice::Bottom);
    let edge = |own: bool| if own { px(SHADOW_ROOM) } else { px(-SLICE_OVER) };
    let shell = card_shell(id, theme).left(px(SHADOW_ROOM)).right(px(SHADOW_ROOM)).top(edge(top)).bottom(edge(bottom));
    let clip = div()
        .absolute()
        .left(px(-SHADOW_ROOM))
        .right(px(-SHADOW_ROOM))
        .top(px(if top { -SHADOW_ROOM } else { 0. }))
        .bottom(px(if bottom { -SHADOW_ROOM } else { 0. }))
        .overflow_hidden()
        .child(shell);
    div().relative().child(clip).child(content)
}

/// An empty, absolutely placed card of the selected kit (elevation 1, not interactive). The horizon Card sits inside
/// an absolute wrapper at full size: Surface sets `position: relative` on its root after applying the caller's
/// styles, so `.absolute()` on the Card itself is dropped.
fn card_shell(id: (&'static str, usize), theme: &Theme) -> Div {
    match *KIT {
        Kit::Horizon => div().absolute().child(Card::new(id).padding(CardPadding::None).size_full()),
        Kit::Plain => div()
            .absolute()
            .rounded(px(theme.radius.card))
            .bg(theme.color.surface)
            .border_1()
            .border_color(theme.color.line_soft)
            .shadow(shadows(theme, 1)),
    }
}

/// Line `line` of a side-by-side group of list cards, each `width` px wide or sharing the row: line 0 is the cards'
/// headers, then one line per list row, then the bottom padding. Cards with fewer rows leave their cell empty.
fn card_group_line(
    cards: &[&ListCard],
    width: Option<f32>,
    block: usize,
    line: usize,
    theme: &Theme,
) -> impl IntoElement {
    div().flex().flex_row().items_start().gap(px(16.)).children(cards.iter().enumerate().map(|(i, card)| {
        let id = ("slice", (block * 100 + i) * 1000 + line);
        let cell = match line {
            0 => Some(sliced(
                id,
                Slice::Top,
                div().p(px(CARD_PAD)).child(card_header((card.title.clone(), card.description.clone()), theme)),
                theme,
            )),
            l if l <= card.rows.len() => Some(sliced(
                id,
                Slice::Middle,
                div().px(px(CARD_PAD)).child(list_line(card, &card.rows[l - 1], theme)),
                theme,
            )),
            l if l == card.rows.len() + 1 => Some(sliced(id, Slice::Bottom, div().h(px(CARD_PAD)), theme)),
            _ => None,
        };
        div()
            .map(|this| match width {
                Some(w) => this.w(px(w)).flex_none(),
                None => this.flex_1().min_w_0(),
            })
            .children(cell)
    }))
}

/// Line `line` of the runs table card: header, table head, one per run, bottom padding.
fn table_card_line(runs: &[Run], block: usize, line: usize, theme: &Theme) -> impl IntoElement {
    let id = ("slice", block * 100_000 + line);
    match line {
        0 => sliced(id, Slice::Top, div().p(px(CARD_PAD)).child(card_header(TABLE_HEADER, theme)), theme),
        1 => sliced(id, Slice::Middle, div().px(px(CARD_PAD)).child(table_head(theme)), theme),
        l if l < runs.len() + 2 => {
            sliced(id, Slice::Middle, div().px(px(CARD_PAD)).child(table_row(&runs[l - 2], theme)), theme)
        }
        _ => sliced(id, Slice::Bottom, div().h(px(CARD_PAD)), theme),
    }
}
