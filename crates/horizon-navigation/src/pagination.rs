//! `Pagination` (web `overlays/Pagination.tsx`; GPUIX `overlays/Pagination.tsx`): page numbers with the first and
//! last page always present, "…" where pages are skipped, and previous / next icon buttons.
//!
//! Pages: `h-hz-control-md min-w-hz-control-md rounded-hz-control px-2 text-hz-base tabular`; the current page is the
//! sunken ghost (`bg-hz-key-down shadow-hz-key-down text-hz-fg`), the others `fg-muted` with `hover:bg-hz-hover-2
//! hover:text-hz-fg`. Gaps: `min-w-6` `fg-subtle` "…". Previous / Next: ghost [`IconButton`]s, disabled at the ends.
//!
//! Page: controlled (`page` + `on_page_change`) or uncontrolled (`default_page`). When Previous or Next disables
//! itself by reaching the first or last page, focus moves to that page's button (web refocus), so keyboard users
//! don't lose focus to a disabled control.

use horizon_core::sp;
use crate::text::tabular;
use gpui::{
    App, ElementId, FocusHandle, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, div, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{IconButton, IconName};
use horizon_core::{ActiveTheme, Surface, interaction};
use std::rc::Rc;

/// One slot of the page row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageEntry {
    Page(usize),
    /// Skipped pages between the first page and the window.
    GapStart,
    /// Skipped pages between the window and the last page.
    GapEnd,
}

/// The page row for `page` (1-based) of `count` with `siblings` pages each side of the current one (web `entries`):
/// first and last always shown, and a gap that would hide a single page shows that page instead.
pub fn page_entries(page: usize, count: usize, siblings: usize) -> Vec<PageEntry> {
    let range = |a: usize, b: usize| (a..=b).map(PageEntry::Page);
    if count <= siblings * 2 + 5 {
        return range(1, count).collect();
    }
    let left = page.saturating_sub(siblings).max(1);
    let right = (page + siblings).min(count);
    let dots_left = left > 3;
    let dots_right = right + 2 < count;
    let edge = 3 + siblings * 2;
    if !dots_left {
        range(1, edge).chain([PageEntry::GapEnd, PageEntry::Page(count)]).collect()
    } else if !dots_right {
        [PageEntry::Page(1), PageEntry::GapStart].into_iter().chain(range(count - edge + 1, count)).collect()
    } else {
        [PageEntry::Page(1), PageEntry::GapStart]
            .into_iter()
            .chain(range(left, right))
            .chain([PageEntry::GapEnd, PageEntry::Page(count)])
            .collect()
    }
}

type PageHandler = Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    page: Option<usize>,
    default_page: usize,
    page_count: usize,
    siblings: usize,
    on_page_change: Option<PageHandler>,
    style: StyleRefinement,
}

impl Pagination {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Pagination {
            id: id.into(),
            page: None,
            default_page: 1,
            page_count: 1,
            siblings: 1,
            on_page_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Controlled current page, 1-based; pair with [`Pagination::on_page_change`].
    pub fn page(mut self, page: usize) -> Self {
        self.page = Some(page);
        self
    }

    /// Initial page when uncontrolled. Default 1.
    pub fn default_page(mut self, page: usize) -> Self {
        self.default_page = page;
        self
    }

    pub fn page_count(mut self, count: usize) -> Self {
        self.page_count = count;
        self
    }

    /// Pages shown each side of the current one. Default 1.
    pub fn siblings(mut self, siblings: usize) -> Self {
        self.siblings = siblings;
        self
    }

    /// Called with the next page (Previous, Next or a page button).
    pub fn on_page_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_page_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Pagination {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Pagination {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Pagination { id, page, default_page, page_count, siblings, on_page_change, style } = self;
        let count = page_count.max(1);
        let state = window.use_keyed_state((id.clone(), "page"), cx, move |_, _| default_page);
        let controlled = page.is_some();
        let current = page.unwrap_or(*state.read(cx)).clamp(1, count);
        let entries = page_entries(current, count, siblings);

        // Focus handles of the page buttons (first and last are always present: the refocus targets).
        let page_id = |p: usize| -> ElementId { (id.clone(), SharedString::from(format!("page-{p}"))).into() };
        let foci: Vec<(usize, interaction::Focus)> = entries
            .iter()
            .filter_map(|e| match e {
                PageEntry::Page(p) => Some(*p),
                _ => None,
            })
            .map(|p| (p, interaction::focus(&page_id(p), window, cx)))
            .collect();
        let handle_of = |p: usize| foci.iter().find(|(q, _)| *q == p).map(|(_, f)| f.handle.clone());
        let first_handle = handle_of(1);
        let last_handle = handle_of(count);

        let go: Rc<dyn Fn(usize, Option<FocusHandle>, &mut Window, &mut App)> = Rc::new({
            let state = state.clone();
            move |to, refocus, window, cx| {
                if to < 1 || to > count || to == current {
                    return;
                }
                if !controlled {
                    state.update(cx, |page, cx| {
                        *page = to;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_page_change {
                    handler(&to, window, cx);
                }
                if let Some(handle) = refocus {
                    window.focus(&handle, cx);
                }
            }
        });

        let theme = cx.theme();
        let c = theme.color;
        let height = theme.space.control_md;
        let radius = theme.radius.control;
        let text = theme.text.base;
        let highlight = theme.depth.highlight.clone();

        let prev = IconButton::new((id.clone(), "prev"), IconName::ChevronLeft)
            .label("Previous page")
            .disabled(current <= 1)
            .on_click({
                let go = go.clone();
                move |_, window, cx| {
                    let to = current - 1;
                    // Reaching page 1 disables Previous: focus the page instead.
                    go(to, (to == 1).then(|| first_handle.clone()).flatten(), window, cx)
                }
            });
        let next = IconButton::new((id.clone(), "next"), IconName::ChevronRight)
            .label("Next page")
            .disabled(current >= count)
            .on_click({
                let go = go.clone();
                move |_, window, cx| {
                    let to = current + 1;
                    go(to, (to == count).then(|| last_handle.clone()).flatten(), window, cx)
                }
            });

        let slots = entries.into_iter().map(|entry| match entry {
            PageEntry::Page(p) => {
                let focus = foci.iter().find(|(q, _)| *q == p).map(|(_, f)| f.clone()).expect("focus per page");
                let selected = p == current;
                let go = go.clone();
                let base = div()
                    .id(page_id(p))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .min_w(px(height))
                    .px(sp(8.))
                    .rounded(px(radius))
                    .text_size(px(text.size))
                    .line_height(px(text.line_height))
                    .font_features(tabular())
                    .cursor_pointer()
                    .track_focus(&focus.handle)
                    .on_click(move |_, window, cx| go(p, None, window, cx))
                    .child(web_text(SharedString::from(p.to_string())));
                let ring = focus.visible.then(|| interaction::focus_ring(radius, c.focus_ring));
                if selected {
                    Surface::on(base, highlight.clone(), radius)
                        .height(height)
                        .text_color(c.fg)
                        .children(ring)
                        .into_any_element()
                } else {
                    let (hover, fg) = (c.hover_2, c.fg);
                    base.relative()
                        .h(px(height))
                        .text_color(c.fg_muted)
                        .hover(move |s| s.bg(hover).text_color(fg))
                        .children(ring)
                        .into_any_element()
                }
            }
            PageEntry::GapStart | PageEntry::GapEnd => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(height))
                .min_w(sp(24.))
                .text_size(px(text.size))
                .line_height(px(text.line_height))
                .text_color(c.fg_subtle)
                .child(web_text("…"))
                .into_any_element(),
        });

        let mut root = div().flex().items_center().gap(sp(4.));
        root.style().refine(&style);
        root.child(prev).children(slots).child(next)
    }
}
