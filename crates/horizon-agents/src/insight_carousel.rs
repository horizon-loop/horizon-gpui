//! `InsightCarousel` (web `ai/InsightCarousel.tsx`, GPUIX `ai/InsightCarousel.tsx`): metric cards a page at a time,
//! with previous and next buttons, one dot per page and a "Page N of M" status.
//!
//! Web: `flex flex-col gap-3`; a grid of `page_size` equal columns (`gap-3`) of Cards holding a `Stat` (label, value,
//! delta, tone, sparkline) and an optional `text-hz-sm fg-muted` body; the pager (only with more than one page)
//! `flex items-center justify-center gap-1`: ghost sm square chevron buttons, dots (`size-hz-control-sm` hit area,
//! a 6 px pill, the current one 16 px `ink-fill`, the others `line-strong`), then the status `ml-2 text-hz-sm
//! fg-muted hz-tabular`.
//!
//! Page: controlled (`page` + `on_page_change`) or uncontrolled (`default_page`, keyed element state). Not ported:
//! the new page's `hz-animate-slide-up` entrance (a page change snaps; reduced-motion web stories show the same) and
//! the focus repair when Previous/Next becomes disabled (GPUI keeps focus on the disabled button's handle).

use horizon_core::sp;
use horizon_chat::look::tabular;
use gpui::{App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px};
use horizon_core::components::text::web_text;
use horizon_core::components::{ButtonVariant, Card, IconButton, IconName};
use horizon_core::{ActiveTheme, Size, Tone, interaction};
use horizon_data::Stat;
use std::rc::Rc;
use std::sync::Arc;

/// One metric card (web `Insight`).
#[derive(Clone, Debug, PartialEq)]
pub struct Insight {
    pub id: SharedString,
    pub title: SharedString,
    pub value: Option<SharedString>,
    pub delta: Option<f64>,
    pub body: Option<SharedString>,
    pub series: Arc<[f32]>,
    pub tone: Option<Tone>,
}

impl Insight {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Insight { id: id.into(), title: title.into(), value: None, delta: None, body: None, series: Arc::new([]), tone: None }
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn delta(mut self, delta: f64) -> Self {
        self.delta = Some(delta);
        self
    }

    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn series(mut self, series: impl Into<Arc<[f32]>>) -> Self {
        self.series = series.into();
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

type PageHandler = Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct InsightCarousel {
    id: ElementId,
    insights: Vec<Insight>,
    page_size: usize,
    page: Option<usize>,
    default_page: usize,
    on_page_change: Option<PageHandler>,
}

impl InsightCarousel {
    pub fn new(id: impl Into<ElementId>, insights: impl IntoIterator<Item = Insight>) -> Self {
        InsightCarousel {
            id: id.into(),
            insights: insights.into_iter().collect(),
            page_size: 3,
            page: None,
            default_page: 0,
            on_page_change: None,
        }
    }

    /// Cards per page. Default 3.
    pub fn page_size(mut self, size: usize) -> Self {
        self.page_size = size.max(1);
        self
    }

    /// Zero-based page. Controlled when set.
    pub fn page(mut self, page: usize) -> Self {
        self.page = Some(page);
        self
    }

    pub fn default_page(mut self, page: usize) -> Self {
        self.default_page = page;
        self
    }

    pub fn on_page_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_page_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for InsightCarousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let InsightCarousel { id, insights, page_size, page, default_page, on_page_change } = self;
        let pages = insights.len().div_ceil(page_size).max(1);
        let local = window.use_keyed_state((id.clone(), "page"), cx, |_, _| default_page);
        let controlled = page.is_some();
        let at = page.unwrap_or_else(|| *local.read(cx)).min(pages - 1);
        let go: Rc<dyn Fn(usize, &mut Window, &mut App)> = {
            let local = local.clone();
            Rc::new(move |to: usize, window: &mut Window, cx: &mut App| {
                let to = to.min(pages - 1);
                if to == at {
                    return;
                }
                if !controlled {
                    local.update(cx, |p, cx| {
                        *p = to;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_page_change {
                    handler(&to, window, cx);
                }
            })
        };
        let dot_focus: Vec<_> = (0..pages)
            .map(|n| interaction::focus(&(id.clone(), SharedString::from(format!("dot-{n}"))).into(), window, cx))
            .collect();
        let theme = cx.theme();
        let c = &theme.color;
        let t = &theme.text;
        let control = theme.space.control_sm;
        let visible = insights.iter().skip(at * page_size).take(page_size);
        let cards = visible.map(|i| {
            let mut stat = Stat::new(i.title.clone(), i.value.clone().unwrap_or_else(|| "n/a".into())).spark(i.series.clone());
            if let Some(delta) = i.delta {
                stat = stat.delta(delta);
            }
            if let Some(tone) = i.tone {
                stat = stat.tone(tone);
            }
            div().flex_1().min_w_0().flex().flex_col().child(
                Card::new((id.clone(), i.id.clone())).flex_1().child(stat).when_some(i.body.clone(), |this, body| {
                    this.child(
                        div()
                            .text_size(px(t.sm.size))
                            .line_height(px(t.sm.line_height))
                            .text_color(c.fg_muted)
                            .child(web_text(body)),
                    )
                }),
            )
        });
        // Empty slots keep the columns equal on a short last page.
        let shown = insights.len().saturating_sub(at * page_size).min(page_size);
        let fillers = (shown..page_size).map(|_| div().flex_1().min_w_0());
        let grid = div().flex().items_stretch().gap(sp(12.)).children(cards).children(fillers);

        let pager = (pages > 1).then(|| {
            let prev = {
                let go = go.clone();
                IconButton::new((id.clone(), "prev"), IconName::ChevronLeft)
                    .label("Previous page")
                    .variant(ButtonVariant::Ghost)
                    .size(Size::Sm)
                    .disabled(at == 0)
                    .on_click(move |_, window, cx| go(at.saturating_sub(1), window, cx))
            };
            let next = {
                let go = go.clone();
                IconButton::new((id.clone(), "next"), IconName::ChevronRight)
                    .label("Next page")
                    .variant(ButtonVariant::Ghost)
                    .size(Size::Sm)
                    .disabled(at + 1 == pages)
                    .on_click(move |_, window, cx| go(at + 1, window, cx))
            };
            let ink = theme.depth.ink.face.background().unwrap_or_else(|| c.ink.into());
            let dots = dot_focus.iter().enumerate().map(|(n, focus)| {
                let go = go.clone();
                let current = n == at;
                div()
                    .id((id.clone(), SharedString::from(format!("page-{n}"))))
                    .relative()
                    .size(px(control))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .track_focus(&focus.handle)
                    .on_click(move |_, window, cx| go(n, window, cx))
                    .child(div().h(sp(6.)).w(px(if current { 16. } else { 6. })).rounded_full().map(|this| {
                        if current { this.bg(ink) } else { this.bg(c.line_strong) }
                    }))
                    .when(focus.visible, |this| this.child(interaction::focus_ring(control / 2., c.focus_ring)))
            });
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap(sp(4.))
                .child(prev)
                .child(div().flex().items_center().children(dots))
                .child(next)
                .child(
                    div()
                        .ml(sp(8.))
                        .text_size(px(t.sm.size))
                        .line_height(px(t.sm.line_height))
                        .text_color(c.fg_muted)
                        .font_features(tabular())
                        .child(web_text(format!("Page {} of {pages}", at + 1))),
                )
        });
        div().flex().flex_col().gap(sp(12.)).child(grid).children(pager)
    }
}
