//! `Breadcrumbs` (web `overlays/Breadcrumbs.tsx`; GPUIX `overlays/Breadcrumbs.tsx`): the path to the current
//! location; long paths fold their middle into a "…" menu.
//!
//! Crumbs: `h-6 max-w-48 gap-1.5 rounded-hz-chip px-1.5`, `text-hz-base` (`sm`: `text-hz-sm`), 14px icons. Links
//! (an `href` or `on_select`) are `fg-muted` with `hover:bg-hz-hover-2 hover:text-hz-fg`; the current (last) crumb is
//! `font-medium fg` at `md` and `fg-muted` at `sm`. Separators: 14px `fg-subtle` chevrons, `gap-0.5`, the row wraps.
//! Above `max_items` (default 4) the crumbs between the first and the last `max_items - 2` collapse into a small ghost
//! icon button that opens a core menu (web DropdownMenu) of the hidden crumbs.

use horizon_core::sp;
use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::{Icon, IconButton, IconName};
use horizon_core::infra::anchor::Anchor;
use horizon_core::infra::menu::{MenuItem, MenuOptions, open_menu};
use horizon_core::infra::overlay::{self, OverlayId};
use horizon_core::components::text::exact_line_with;
use horizon_core::{ActiveTheme, Size, interaction, url};
use std::rc::Rc;

type SelectHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// One crumb.
#[derive(Clone)]
pub struct BreadcrumbItem {
    label: SharedString,
    icon: Option<IconName>,
    href: Option<SharedString>,
    /// `href` skips the allowlist ([`BreadcrumbItem::href_unchecked`]).
    href_unchecked: bool,
    on_select: Option<SelectHandler>,
}

impl BreadcrumbItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        BreadcrumbItem { label: label.into(), icon: None, href: None, href_unchecked: false, on_select: None }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A link crumb: opened with the platform (`cx.open_url`) unless [`BreadcrumbItem::on_select`] handles it, when
    /// the allowlist in `horizon_core::url` passes it (`http://`, `https://`, `mailto:`). Other URLs (relative paths,
    /// `#`, other schemes) keep the link look and do nothing; use `on_select` for in-app navigation.
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self.href_unchecked = false;
        self
    }

    /// Like [`BreadcrumbItem::href`] without the allowlist: opens any URL (`file:`, custom app schemes, local paths)
    /// with the platform handler. Never use it with untrusted data.
    pub fn href_unchecked(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self.href_unchecked = true;
        self
    }

    /// Called when the crumb (or its overflow-menu row) is chosen.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    fn interactive(&self) -> bool {
        self.href.is_some() || self.on_select.is_some()
    }

    fn select(&self, window: &mut Window, cx: &mut App) {
        match (&self.on_select, &self.href) {
            (Some(handler), _) => handler(window, cx),
            (None, Some(href)) if self.href_unchecked => cx.open_url(href),
            (None, Some(href)) => {
                url::open_url(href, cx);
            }
            (None, None) => {}
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BreadcrumbsSize {
    Sm,
    #[default]
    Md,
}

enum Slot {
    Item { item: BreadcrumbItem, index: usize, last: bool },
    More(Vec<BreadcrumbItem>),
}

/// The crumbs to show for `count` items and `max_items` (web `slots`): `None` = show all, `Some(range)` = the hidden
/// middle range (indexes into the items).
pub fn hidden_range(count: usize, max_items: usize) -> Option<std::ops::Range<usize>> {
    let tail = max_items.saturating_sub(2).max(1);
    (count > max_items && count > tail + 1).then(|| 1..count - tail)
}

fn crumb_id(id: &ElementId, index: usize) -> ElementId {
    (id.clone(), SharedString::from(format!("crumb-{index}"))).into()
}

#[derive(IntoElement)]
pub struct Breadcrumbs {
    id: ElementId,
    items: Vec<BreadcrumbItem>,
    max_items: usize,
    size: BreadcrumbsSize,
    default_overflow_open: bool,
    style: StyleRefinement,
}

impl Breadcrumbs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Breadcrumbs {
            id: id.into(),
            items: Vec::new(),
            max_items: 4,
            size: BreadcrumbsSize::Md,
            default_overflow_open: false,
            style: StyleRefinement::default(),
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Above this many items the middle collapses into a "…" menu. Default 4.
    pub fn max_items(mut self, max_items: usize) -> Self {
        self.max_items = max_items;
        self
    }

    pub fn size(mut self, size: BreadcrumbsSize) -> Self {
        self.size = size;
        self
    }

    /// Specimen aid: open the overflow menu after the first frame.
    pub fn default_overflow_open(mut self, open: bool) -> Self {
        self.default_overflow_open = open;
        self
    }
}

impl Styled for Breadcrumbs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct OverflowState {
    overlay: Option<OverlayId>,
    initialized: bool,
}

/// Opens or closes the overflow menu of `hidden` crumbs against `anchor`.
fn toggle_menu(
    state: &gpui::Entity<OverflowState>,
    anchor: &Anchor,
    hidden: &[BreadcrumbItem],
    keyboard: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(id) = state.read(cx).overlay.filter(|id| overlay::is_open(*id, window, cx)) {
        overlay::close(id, window, cx);
        return;
    }
    let items: Vec<MenuItem> = hidden
        .iter()
        .enumerate()
        .map(|(j, crumb)| {
            let crumb = crumb.clone();
            let row = MenuItem::action(SharedString::from(format!("h{j}")), crumb.label.clone());
            let row = match crumb.icon {
                Some(icon) => row.icon(icon),
                None => row,
            };
            row.on_select(move |window, cx| crumb.select(window, cx))
        })
        .collect();
    let weak = state.downgrade();
    let options = MenuOptions {
        highlight_first: keyboard,
        keep_open_on: Some(anchor.clone()),
        on_close: Some(Rc::new(move |_, _, cx| {
            let _ = weak.update(cx, |state, cx| {
                state.overlay = None;
                cx.notify();
            });
        })),
        ..MenuOptions::default()
    };
    if let Some((id, _)) = open_menu(anchor.clone(), items, options, window, cx) {
        state.update(cx, |state, cx| {
            state.overlay = Some(id);
            cx.notify();
        });
    }
}

impl RenderOnce for Breadcrumbs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Breadcrumbs { id, items, max_items, size, default_overflow_open, style } = self;
        let count = items.len();
        let slots: Vec<Slot> = match hidden_range(count, max_items) {
            Some(hidden) => {
                let mut items = items.into_iter().enumerate();
                let (_, first) = items.next().expect("non-empty");
                let mut slots = vec![Slot::Item { item: first, index: 0, last: false }];
                let more: Vec<_> = items.by_ref().take(hidden.len()).map(|(_, item)| item).collect();
                slots.push(Slot::More(more));
                slots.extend(items.map(|(index, item)| Slot::Item { item, index, last: index == count - 1 }));
                slots
            }
            None => items
                .into_iter()
                .enumerate()
                .map(|(index, item)| Slot::Item { item, index, last: index == count - 1 })
                .collect(),
        };

        // Window-dependent parts first: crumb focus, the overflow anchor and its state.
        let foci: Vec<Option<interaction::Focus>> = slots
            .iter()
            .map(|slot| match slot {
                Slot::Item { item, index, last } if item.interactive() && !last => {
                    Some(interaction::focus(&crumb_id(&id, *index), window, cx))
                }
                _ => None,
            })
            .collect();
        let overflow = slots.iter().any(|slot| matches!(slot, Slot::More(_))).then(|| {
            let anchor = Anchor::keyed((id.clone(), "more-anchor"), window, cx);
            let state = window.use_keyed_state((id.clone(), "more"), cx, |_, _| OverflowState::default());
            (anchor, state)
        });
        if let Some((anchor, state)) = &overflow {
            let first = !state.read(cx).initialized;
            if first {
                state.update(cx, |state, _| state.initialized = true);
                if default_overflow_open {
                    let (anchor, state) = (anchor.clone(), state.clone());
                    let hidden: Vec<_> = slots
                        .iter()
                        .find_map(|slot| match slot {
                            Slot::More(hidden) => Some(hidden.clone()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    window.defer(cx, move |window, cx| toggle_menu(&state, &anchor, &hidden, false, window, cx));
                }
            }
        }

        // Labels at their exact advance: GPUI ceils text widths and a wrapping row of crumbs would drift (and wrap
        // where the web does not).
        let text_size = match size {
            BreadcrumbsSize::Md => cx.theme().text.base.size,
            BreadcrumbsSize::Sm => cx.theme().text.sm.size,
        };
        let mut labels: Vec<Option<gpui::Div>> = slots
            .iter()
            .map(|slot| match slot {
                Slot::Item { item, last, .. } => {
                    let weight = (*last && size == BreadcrumbsSize::Md).then_some(FontWeight::MEDIUM);
                    Some(exact_line_with(item.label.clone(), text_size, None, weight, window))
                }
                Slot::More(_) => None,
            })
            .collect();

        let theme = cx.theme();
        let c = theme.color;
        let text = match size {
            BreadcrumbsSize::Md => theme.text.base,
            BreadcrumbsSize::Sm => theme.text.sm,
        };
        let chip = theme.radius.chip;

        let separator = || Icon::new(IconName::ChevronRight).size(sp(14.)).color(c.fg_subtle);
        let crumbs = slots.into_iter().zip(foci).enumerate().map(|(i, (slot, focus))| {
            let content = match slot {
                Slot::Item { item, index, last } => {
                    let interactive = item.interactive() && !last;
                    let label = div().flex().min_w_0().overflow_hidden().children(labels[i].take());
                    let base = div()
                        .id(crumb_id(&id, index))
                        .relative()
                        .flex()
                        .items_center()
                        .gap(sp(6.))
                        .h(sp(24.))
                        .max_w(sp(192.))
                        .px(sp(6.))
                        .rounded(px(chip))
                        .text_size(px(text.size))
                        .line_height(px(text.line_height))
                        .children(item.icon.map(|icon| Icon::new(icon).size(sp(14.))))
                        .child(label);
                    if last {
                        match size {
                            BreadcrumbsSize::Md => base.font_weight(FontWeight::MEDIUM).text_color(c.fg),
                            BreadcrumbsSize::Sm => base.text_color(c.fg_muted),
                        }
                        .into_any_element()
                    } else if interactive {
                        let focus = focus.expect("interactive crumb has focus");
                        let (hover, fg) = (c.hover_2, c.fg);
                        base.text_color(c.fg_muted)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover).text_color(fg))
                            .track_focus(&focus.handle)
                            .on_click(move |_, window, cx| item.select(window, cx))
                            .when(focus.visible, |this| this.child(interaction::focus_ring(chip, c.focus_ring)))
                            .into_any_element()
                    } else {
                        base.text_color(c.fg_muted).into_any_element()
                    }
                }
                Slot::More(hidden) => {
                    let (anchor, state) = overflow.clone().expect("overflow state");
                    let hidden = Rc::new(hidden);
                    let button = IconButton::new((id.clone(), "more"), IconName::MoreHorizontal)
                        .label("More path segments")
                        .size(Size::Sm)
                        .on_click({
                            let anchor = anchor.clone();
                            move |event: &ClickEvent, window, cx| {
                                let keyboard = matches!(event, ClickEvent::Keyboard(_));
                                toggle_menu(&state, &anchor, &hidden, keyboard, window, cx)
                            }
                        });
                    anchor.track(button).into_any_element()
                }
            };
            div().flex().items_center().gap(sp(2.)).when(i > 0, |this| this.child(separator())).child(content)
        });

        let mut root = div().flex().flex_wrap().items_center().gap(sp(2.));
        root.style().refine(&style);
        root.children(crumbs)
    }
}

#[cfg(test)]
mod tests {
    use super::BreadcrumbItem;
    use gpui::{Context, IntoElement, Render, TestAppContext, VisualTestContext, Window, div};

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn href_opens_only_allowlisted_urls(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        let select = |item: BreadcrumbItem, cx: &mut VisualTestContext| {
            cx.update(|window, cx| item.select(window, cx));
            cx.opened_url()
        };
        assert_eq!(select(BreadcrumbItem::new("a").href("/Applications/Calculator.app"), cx), None);
        assert_eq!(select(BreadcrumbItem::new("a").href("#"), cx), None);
        let web = "https://example.com";
        assert_eq!(select(BreadcrumbItem::new("a").href(web), cx).as_deref(), Some(web));
        let file = "file:///Applications/Calculator.app";
        assert_eq!(select(BreadcrumbItem::new("a").href_unchecked(file), cx).as_deref(), Some(file));
    }
}
