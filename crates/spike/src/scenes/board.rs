//! Scene `board`: a task board (draft F4). Four columns
//! (Backlog 90, Todo 60, In Progress 35, In Review 15 = 200 cards, `data::board`), each scrolling on its own.
//!
//! Architecture variants, picked with `SPIKE_BOARD` so `measure` can compare them on the same scene:
//! - `columns` (default): every column is its own entity holding a `list()` (virtualized, variable heights) and is
//!   embedded with `.cached(..)` at a fixed size. Scrolling one column, or hovering a card in it, re-renders only that
//!   column's visible rows; the other columns replay last frame's prepaint and paint.
//! - `flat`: one view owns all four `list()`s. Any scroll or hover re-renders the visible rows of every column.
//! - `scroll`: one view, plain `overflow_y_scroll` columns holding all 200 cards (no virtualization).
//! - `cards`: every card is its own entity, embedded `.cached(..)` once the list has measured its height; columns are
//!   uncached entities (a re-rendering cached ancestor would force every nested cache to refresh). A hover
//!   re-renders one card; everything else replays, but every scroll re-renders the whole board view tree.

use super::data::{self, KIT, Kit, StatusKind, Task};
use gpui::{
    AnyElement, AnyView, App, AppContext, BoxShadow, Context, Entity, FontWeight, Hsla, IntoElement, ListAlignment,
    ListState, ParentElement, Render, SharedString, StyleRefinement, Styled, Window, div, list, prelude::*, px,
};
use horizon::prelude::{Card, CardPadding, CatColor, Icon, IconName, Tag, Text, TextSize};
use horizon::{ActiveTheme, Theme};
use std::cell::Cell;
use std::rc::Rc;

/// Card width (reference `COLUMN_W`).
const CARD_W: f32 = 232.;
/// Side room inside a column so card drop shadows are not clipped by the list's content mask.
const COLUMN_PAD_X: f32 = 6.;
const COLUMN_W: f32 = CARD_W + 2. * COLUMN_PAD_X;
/// Board padding left of the first column's cards: 10 + 6 = 16 px, the board's reference padding.
const BOARD_PAD_X: f32 = 10.;
const TOP_BAR_H: f32 = 52.;
/// Rows measured above and below the viewport.
const OVERDRAW: f32 = 200.;

/// x of the Backlog column's centre in window px: where `measure` scrolls (`scenes/mod.rs`).
pub const FIRST_COLUMN_CENTRE_X: f32 = BOARD_PAD_X + COLUMN_W / 2.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Columns,
    Flat,
    Scroll,
    Cards,
}

impl Layout {
    fn from_env() -> Self {
        match std::env::var("SPIKE_BOARD").as_deref() {
            Ok("flat") => Layout::Flat,
            Ok("scroll") => Layout::Scroll,
            Ok("cards") => Layout::Cards,
            Ok("columns") | Err(_) => Layout::Columns,
            Ok(other) => panic!("SPIKE_BOARD: unknown layout `{other}` (columns, flat, scroll, cards)"),
        }
    }
}

pub fn build(_window: &mut Window, cx: &mut App) -> AnyView {
    let layout = Layout::from_env();
    cx.new(|cx| Board::new(layout, cx)).into()
}

/// One status column's data and list state.
struct ColumnData {
    index: usize,
    status: data::Status,
    list: ListState,
}

impl ColumnData {
    fn new(index: usize, status: data::Status) -> Self {
        let list = ListState::new(status.tasks.len(), ListAlignment::Top, px(OVERDRAW));
        ColumnData { index, status, list }
    }

    fn header(&self, theme: &Theme) -> impl IntoElement {
        column_header(&self.status, theme)
    }

    fn row(&self, ix: usize, cx: &App) -> AnyElement {
        let theme = cx.theme();
        div()
            .px(px(COLUMN_PAD_X))
            .py(px(4.))
            .child(task_card(&self.status.tasks[ix], theme))
            .into_any_element()
    }
}

/// `SPIKE_BOARD=columns|cards`: a column as its own view. With `cards`, each card is an entity too.
struct Column {
    data: ColumnData,
    cards: Option<Cards>,
}

/// `SPIKE_BOARD=cards`: card entities and their measured heights. A cached view needs a definite size, so a card is
/// embedded uncached until its first prepaint records its height (the list's own measurements are borrowed while it
/// renders rows: `ListState::bounds_for_item` from a row panics with "RefCell already mutably borrowed").
struct Cards {
    views: Vec<Entity<CardView>>,
    heights: Rc<[Cell<f32>]>,
}

impl Column {
    fn row(&self, ix: usize, cx: &App) -> AnyElement {
        let Some(cards) = &self.cards else { return self.data.row(ix, cx) };
        let card = cards.views[ix].clone();
        let row = div().px(px(COLUMN_PAD_X)).py(px(4.));
        match cards.heights[ix].get() {
            0. => {
                let heights = cards.heights.clone();
                row.on_children_prepainted(move |bounds, _, _| heights[ix].set(bounds[0].size.height.into()))
                    .child(card)
                    .into_any_element()
            }
            height => row
                .child(card.cached(StyleRefinement::default().w(px(CARD_W)).h(px(height))))
                .into_any_element(),
        }
    }
}

impl Render for Column {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = list(self.data.list.clone(), cx.processor(|this: &mut Self, ix, _, cx| this.row(ix, cx)));
        column_frame(self.data.header(cx.theme()), rows.flex_1().min_h_0())
    }
}

/// `SPIKE_BOARD=cards`: one card as its own view, so its `.hover()` notifies only this view.
struct CardView(Task);

impl Render for CardView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        task_card(&self.0, cx.theme())
    }
}

enum Body {
    Columns(Vec<Entity<Column>>),
    Flat(Vec<ColumnData>),
}

struct Board {
    body: Body,
    layout: Layout,
}

impl Board {
    fn new(layout: Layout, cx: &mut Context<Self>) -> Self {
        let columns = data::board().into_iter().enumerate().map(|(ix, status)| ColumnData::new(ix, status));
        let body = match layout {
            Layout::Columns | Layout::Cards => Body::Columns(
                columns
                    .map(|data| {
                        let cards = (layout == Layout::Cards).then(|| Cards {
                            views: data.status.tasks.iter().map(|task| cx.new(|_| CardView(task.clone()))).collect(),
                            heights: data.status.tasks.iter().map(|_| Cell::new(0.)).collect(),
                        });
                        cx.new(|_| Column { data, cards })
                    })
                    .collect(),
            ),
            Layout::Flat | Layout::Scroll => Body::Flat(columns.collect()),
        };
        Board { body, layout }
    }

    fn columns(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        match &self.body {
            Body::Columns(columns) if self.layout == Layout::Cards => {
                columns.iter().map(|column| column.clone().into_any_element()).collect()
            }
            Body::Columns(columns) => columns
                .iter()
                .map(|column| {
                    column
                        .clone()
                        .cached(StyleRefinement::default().w(px(COLUMN_W)).h_full().flex_none())
                        .into_any_element()
                })
                .collect(),
            Body::Flat(columns) if self.layout == Layout::Flat => columns
                .iter()
                .map(|column| {
                    let c = column.index;
                    let rows = list(
                        column.list.clone(),
                        cx.processor(move |this: &mut Self, ix, _, cx| match &this.body {
                            Body::Flat(columns) => columns[c].row(ix, cx),
                            Body::Columns(_) => unreachable!(),
                        }),
                    );
                    column_frame(column.header(cx.theme()), rows.flex_1().min_h_0()).into_any_element()
                })
                .collect(),
            Body::Flat(columns) => columns
                .iter()
                .map(|column| {
                    let theme = cx.theme();
                    let rows = div()
                        .id(("column", column.index))
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .children(
                            (0..column.status.tasks.len())
                                .map(|ix| column.row(ix, cx)),
                        );
                    column_frame(column.header(theme), rows).into_any_element()
                })
                .collect(),
        }
    }
}

impl Render for Board {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = self.columns(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(top_bar(cx.theme()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .px(px(BOARD_PAD_X))
                    .pt(px(10.))
                    .children(columns),
            )
    }
}

fn column_frame(header: impl IntoElement, rows: impl IntoElement) -> impl IntoElement {
    div().flex().flex_col().w(px(COLUMN_W)).h_full().flex_none().child(header).child(rows)
}

fn cat(theme: &Theme, n: u8) -> Hsla {
    let c = &theme.color;
    match n {
        1 => c.cat_1,
        2 => c.cat_2,
        3 => c.cat_3,
        4 => c.cat_4,
        5 => c.cat_5,
        6 => c.cat_6,
        7 => c.cat_7,
        _ => c.cat_8,
    }
}

fn text_xs(theme: &Theme) -> gpui::Div {
    div().text_size(px(theme.text.xs.size)).line_height(px(theme.text.xs.line_height))
}

fn text_sm(theme: &Theme) -> gpui::Div {
    div().text_size(px(theme.text.sm.size)).line_height(px(theme.text.sm.line_height))
}

// ---------------------------------------------------------------------------------------------------------------
// Chrome: top bar and column header.

fn top_bar(theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let chip = |label: &'static str| {
        text_xs(theme)
            .px(px(6.))
            .py(px(1.))
            .rounded(px(theme.radius.chip))
            .bg(c.hover_2)
            .text_color(c.fg_muted)
            .font_family(theme.font.mono.clone())
            .child(label)
    };
    let segment = |label: &'static str, on: bool| {
        text_sm(theme)
            .px(px(10.))
            .py(px(3.))
            .rounded(px(theme.radius.control - 2.))
            .when(on, |this| this.bg(c.raised).text_color(c.fg))
            .when(!on, |this| this.text_color(c.fg_muted))
            .child(label)
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .flex_none()
        .h(px(TOP_BAR_H))
        .px(px(16.))
        .gap(px(10.))
        .border_b_1()
        .border_color(c.line_soft)
        .child(
            div()
                .text_size(px(theme.text.lg.size))
                .line_height(px(theme.text.lg.line_height))
                .font_weight(FontWeight::SEMIBOLD)
                .child("tasks"),
        )
        .child(chip("OLY"))
        .child(text_xs(theme).font_family(theme.font.mono.clone()).text_color(c.fg_subtle).child("~/Developer/tasks"))
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .flex_row()
                .p(px(2.))
                .rounded(px(theme.radius.control))
                .bg(c.well)
                .child(segment("Board", true))
                .child(segment("List", false)),
        )
        .child(
            text_sm(theme)
                .w(px(220.))
                .px(px(10.))
                .py(px(5.))
                .rounded(px(theme.radius.field))
                .bg(c.field)
                .text_color(c.fg_subtle)
                .child("Filter tasks"),
        )
        .child(
            text_sm(theme)
                .px(px(12.))
                .py(px(5.))
                .rounded(px(theme.radius.control))
                .bg(c.ink)
                .text_color(c.on_ink)
                .font_weight(FontWeight::MEDIUM)
                .child("New task"),
        )
}

fn column_header(status: &data::Status, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let hue = cat(theme, status.cat);
    let button = |icon: IconName| {
        div()
            .size(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(theme.radius.chip))
            .child(Icon::new(icon).size(px(16.)).color(c.fg_muted))
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .flex_none()
        .h(px(32.))
        .mx(px(COLUMN_PAD_X))
        .mb(px(4.))
        .px(px(4.))
        .gap(px(8.))
        .child(status_glyph(status.kind, hue, theme))
        .child(div().font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(status.name))
        .child(text_sm(theme).text_color(c.fg_subtle).child(SharedString::from(status.tasks.len().to_string())))
        .child(div().flex_1())
        .child(button(IconName::Plus))
        .child(button(IconName::MoreHorizontal))
}

/// Reference `StatusIcon` with divs: dashed ring (backlog), ring (todo), ring + half disc (started, review).
fn status_glyph(kind: StatusKind, hue: Hsla, _theme: &Theme) -> impl IntoElement {
    let ring = div().size(px(14.)).rounded_full().border(px(1.5)).border_color(hue).flex().items_center();
    match kind {
        StatusKind::Backlog => ring.border_dashed(),
        StatusKind::Unstarted => ring,
        StatusKind::Started | StatusKind::Review => {
            ring.justify_end().child(div().w(px(3.5)).h(px(7.)).mr(px(1.5)).rounded_r_full().bg(hue))
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Task card (reference `TaskCard`/`CardBody`), built by the kit `SPIKE_CARDS` picks (`data::KIT`). In `plain` the text is
// divs too, so the whole card is hand-rolled.

fn task_card(task: &Task, theme: &Theme) -> AnyElement {
    match *KIT {
        Kit::Horizon => horizon_card(task, theme).into_any_element(),
        Kit::Plain => plain_card(task, theme).into_any_element(),
    }
}

const CATS: [CatColor; 8] = CatColor::ALL;

fn horizon_card(task: &Task, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let meta = |icon: IconName, text: SharedString, done: bool| {
        let color = if done { c.success_fg } else { c.fg_subtle };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.))
            .h(px(22.))
            .child(Icon::new(icon).size(px(12.)).color(color))
            .child(Text::new(text).size(TextSize::Xs).color(color))
    };
    let fraction = |(done, total): (u8, u8)| SharedString::from(format!("{done}/{total}"));
    let priority = match task.priority {
        1 => Icon::new(IconName::AlertCircle).color(c.danger),
        2 => Icon::new(IconName::SignalHigh).color(c.fg_muted),
        3 => Icon::new(IconName::SignalMedium).color(c.fg_muted),
        4 => Icon::new(IconName::SignalLow).color(c.fg_muted),
        _ => Icon::new(IconName::MoreHorizontal).color(c.fg_subtle),
    };
    let foot = task.has_foot().then(|| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap_x(px(10.))
            .gap_y(px(6.))
            .children(task.labels.iter().map(|&label| {
                let label = &data::LABELS[label];
                Tag::new(label.name).cat(CATS[label.cat as usize - 1])
            }))
            .when_some(task.subtasks, |this, n| this.child(meta(IconName::GitBranch, fraction(n), false)))
            .when_some(task.checklist, |this, n| this.child(meta(IconName::ListChecks, fraction(n), n.0 == n.1)))
            .when(task.attachments > 0, |this| {
                this.child(meta(IconName::Paperclip, task.attachments.to_string().into(), false))
            })
            .when_some(task.due.clone(), |this, due| this.child(meta(IconName::Calendar, due, false)))
    });
    Card::new(("task", task.id as usize))
        .w(px(CARD_W))
        .padding(CardPadding::Sm)
        .interactive(true)
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(Text::new(task.reference.clone()).size(TextSize::Xs).mono().color(c.fg_subtle))
                        .child(priority.size(px(14.))),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .when(foot.is_some(), |this| this.mb(px(10.)))
                        .child(Text::new(task.title.clone()).weight(FontWeight::MEDIUM).line_clamp(2)),
                )
                .children(foot),
        )
}

fn shadows(theme: &Theme, level: usize) -> Vec<BoxShadow> {
    let depth = &theme.depth.elevation[level];
    depth.shadow.iter().chain(depth.tight.iter()).cloned().collect()
}

fn plain_card(task: &Task, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let hover = shadows(theme, 2);
    div()
        .id(("task", task.id as usize))
        .w(px(CARD_W))
        .p(px(12.))
        .flex()
        .flex_col()
        .rounded(px(theme.radius.card))
        .bg(c.raised)
        .border_1()
        .border_color(c.line_soft)
        .shadow(shadows(theme, 1))
        .cursor_pointer()
        .hover(move |style| style.shadow(hover))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(text_xs(theme).font_family(theme.font.mono.clone()).text_color(c.fg_subtle).child(task.reference.clone()))
                .child(priority_glyph(task.priority, theme)),
        )
        .child(
            div()
                .mt(px(4.))
                .when(task.has_foot(), |this| this.mb(px(10.)))
                .font_weight(FontWeight::MEDIUM)
                .line_clamp(2)
                .text_ellipsis()
                .child(task.title.clone()),
        )
        .when(task.has_foot(), |this| this.child(card_foot(task, theme)))
}

fn card_foot(task: &Task, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let meta = |text: String, done: bool| {
        let color = if done { c.success_fg } else { c.fg_subtle };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.))
            .h(px(22.))
            .child(div().size(px(10.)).rounded(px(2.)).border_1().border_color(color))
            .child(text_xs(theme).text_color(color).child(text))
    };
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x(px(10.))
        .gap_y(px(6.))
        .children(task.labels.iter().map(|&label| {
            let label = &data::LABELS[label];
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .h(px(22.))
                .px(px(8.))
                .rounded(px(11.))
                .bg(c.hover_2)
                .child(div().size(px(6.)).rounded_full().bg(cat(theme, label.cat)))
                .child(text_sm(theme).text_color(c.fg_muted).child(label.name))
        }))
        .when_some(task.subtasks, |this, (done, total)| this.child(meta(format!("{done}/{total}"), false)))
        .when_some(task.checklist, |this, (done, total)| this.child(meta(format!("{done}/{total}"), done == total)))
        .when(task.attachments > 0, |this| this.child(meta(task.attachments.to_string(), false)))
        .when_some(task.due.clone(), |this, due| this.child(meta(due.to_string(), false)))
}

/// Reference `PriorityIcon` with divs: three bars filled by level, a red square for urgent, dashes for none.
fn priority_glyph(priority: data::Priority, theme: &Theme) -> impl IntoElement {
    let c = &theme.color;
    let glyph = div().size(px(14.)).flex().flex_row().items_end().justify_between().px(px(1.5)).pb(px(1.5));
    match priority {
        1 => div()
            .size(px(14.))
            .rounded(px(3.))
            .bg(c.danger)
            .flex()
            .items_center()
            .justify_center()
            .child(div().w(px(1.5)).h(px(6.)).rounded(px(0.75)).bg(c.canvas)),
        0 => glyph.items_center().children((0..3).map(|_| div().w(px(2.5)).h(px(1.5)).rounded(px(0.75)).bg(c.fg_subtle))),
        level => {
            let filled = 5 - level as usize;
            glyph.children([4., 7.5, 11.].into_iter().enumerate().map(move |(ix, h)| {
                div().w(px(2.75)).h(px(h)).rounded(px(0.75)).bg(if ix < filled { c.fg_muted } else { c.line_strong })
            }))
        }
    }
}
