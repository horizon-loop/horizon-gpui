//! `ContextTray` (web `ai/ContextTray.tsx`, GPUIX `ai/ContextTray.tsx`): the things an agent can see, as 200px cards
//! (kind icon, label, detail, token count) in a scrolling row or a wrapping grid. Pin and Remove show while the card
//! is hovered or one of them has focus; a pinned item keeps its (filled) pin visible.
//!
//! The host owns the list: removing and pinning are callbacks. Hover deepens the card's shadow to `shadow-hz-2`;
//! the web's 1px lift is dropped (hover never moves anything). The web's staggered `hz-animate-pop-in` entrance is not
//! ported (a row re-entering a virtualized list would replay it).

use horizon_core::sp;
use crate::look::tabular;
use crate::types::format_tokens;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, Refineable, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, prelude::FluentBuilder, px, svg,
};
use horizon_core::components::text::web_text;
use horizon_core::components::icon::DEFAULT_STROKE;
use horizon_core::interaction;
use horizon_core::prelude::*;
use std::rc::Rc;

/// What a context item is (web `ContextItem["kind"]`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContextKind {
    #[default]
    File,
    Selection,
    Symbol,
    Url,
    Doc,
    Terminal,
    Image,
}

impl ContextKind {
    /// The glyph of a non-file kind (web `KIND_ICON`); files draw a `FileIcon`.
    fn icon(self) -> Option<IconName> {
        match self {
            ContextKind::File => None,
            ContextKind::Selection => Some(IconName::TextCursor),
            ContextKind::Symbol => Some(IconName::Hash),
            ContextKind::Url => Some(IconName::Globe),
            ContextKind::Doc => Some(IconName::FileText),
            ContextKind::Terminal => Some(IconName::Terminal),
            ContextKind::Image => Some(IconName::Image),
        }
    }
}

/// One thing in the agent's context (web `ContextItem`).
#[derive(Clone, Debug, PartialEq)]
pub struct ContextItem {
    pub id: SharedString,
    pub kind: ContextKind,
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub tokens: Option<u64>,
    /// Files: the icon's kind; default from the label's extension.
    pub file_kind: Option<FileKind>,
    pub pinned: bool,
}

impl ContextItem {
    pub fn new(id: impl Into<SharedString>, kind: ContextKind, label: impl Into<SharedString>) -> Self {
        ContextItem {
            id: id.into(),
            kind,
            label: label.into(),
            detail: None,
            tokens: None,
            file_kind: None,
            pinned: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn tokens(mut self, tokens: u64) -> Self {
        self.tokens = Some(tokens);
        self
    }

    pub fn file_kind(mut self, kind: FileKind) -> Self {
        self.file_kind = Some(kind);
        self
    }

    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }
}

/// Web `layout`: a horizontally scrolling row (default) or a wrapping grid of 200px columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContextTrayLayout {
    #[default]
    Row,
    Grid,
}

type RemoveHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type PinHandler = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;

/// Card width (web `w-[200px]`).
const CARD_W: f32 = 200.;
/// Label row padding while the actions show (web `pr-11`).
const ACTIONS_W: f32 = 44.;
/// Group name of a card, for the reveal-on-hover styles.
const CARD_GROUP: &str = "hz-context-card";
/// Group name of an action button, for its glyph's hover colour.
const ACTION_GROUP: &str = "hz-context-action";

/// See the module docs.
#[derive(IntoElement)]
pub struct ContextTray {
    id: ElementId,
    items: Vec<ContextItem>,
    on_remove: Option<RemoveHandler>,
    on_pin_change: Option<PinHandler>,
    layout: ContextTrayLayout,
    style: StyleRefinement,
}

impl ContextTray {
    /// `id` keys the row's scroll state and every card (with the item ids).
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = ContextItem>) -> Self {
        ContextTray {
            id: id.into(),
            items: items.into_iter().collect(),
            on_remove: None,
            on_pin_change: None,
            layout: ContextTrayLayout::Row,
            style: StyleRefinement::default(),
        }
    }

    pub fn layout(mut self, layout: ContextTrayLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Remove pressed on the item with this id.
    pub fn on_remove(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }

    /// Pin pressed: the item id and its next pinned state.
    pub fn on_pin_change(mut self, handler: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_pin_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for ContextTray {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A 20px action button (web `ACTION`): `fg-muted` glyph, hover `bg hover` + `fg`; `active` (pinned) sits on
/// `inset` in `fg` with the glyph filled. Hidden (opacity 0) unless `shown` or the card is hovered.
fn action(
    id: ElementId,
    icon: IconName,
    active: bool,
    shown: bool,
    focus: &interaction::Focus,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    theme: &Theme,
) -> Stateful<Div> {
    let c = &theme.color;
    let radius = theme.radius.chip;
    div()
        .id(id)
        .group(ACTION_GROUP)
        .track_focus(&focus.handle)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sp(20.))
        .rounded(px(radius))
        .when(active, |this| this.bg(c.inset))
        .when(!active, |this| this.hover(|s| s.bg(c.hover)))
        .when(!shown, |this| this.opacity(0.).group_hover(CARD_GROUP, |s| s.opacity(1.)))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(
            svg()
                .path(icon.variant_path(DEFAULT_STROKE, active))
                .size(sp(14.))
                .flex_none()
                .text_color(if active { c.fg } else { c.fg_muted })
                .group_hover(ACTION_GROUP, |s| s.text_color(c.fg)),
        )
        .when(focus.visible, |this| this.child(interaction::focus_ring(radius, c.focus_ring)))
}

impl RenderOnce for ContextTray {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Focus handles first (they need `&mut App`), then the theme.
        let focus: Vec<_> = self
            .items
            .iter()
            .map(|item| {
                let card: ElementId = (self.id.clone(), item.id.clone()).into();
                let pin = interaction::focus(&(card.clone(), "pin").into(), window, cx);
                let remove = interaction::focus(&(card.clone(), "remove").into(), window, cx);
                let inside = pin.handle.is_focused(window) || remove.handle.is_focused(window);
                (card, pin, remove, inside)
            })
            .collect();

        let theme = cx.theme();
        let c = &theme.color;
        let (base_t, sm, xs) = (theme.text.base, theme.text.sm, theme.text.xs);
        let rest = theme.depth.elevation[1].clone();
        let hover = theme.depth.elevation_on(2, theme.oklch.surface);

        let cards = self.items.into_iter().zip(focus).map(|(item, (card_id, pin, remove, inside))| {
            let kind_icon = match item.kind.icon() {
                Some(icon) => Icon::new(icon).size(sp(16.)).color(c.fg_muted).into_any_element(),
                None => FileIcon::new(item.file_kind.unwrap_or_else(|| file_kind_from_name(&item.label)))
                    .into_any_element(),
            };
            let reveal = inside;
            let pin_click = self.on_pin_change.clone();
            let remove_click = self.on_remove.clone();
            let (pin_id, remove_id, next) = (item.id.clone(), item.id.clone(), !item.pinned);
            let pin_selector = item.id.clone();
            let remove_selector = item.id.clone();
            let card_selector = item.id.clone();
            let base = div()
                .id(card_id.clone())
                .debug_selector(move || format!("hz-context-card-{card_selector}"))
                .group(CARD_GROUP)
                .relative()
                .flex()
                .flex_col()
                .flex_none()
                .gap(sp(4.))
                .w(px(CARD_W))
                .p(sp(10.));
            Surface::on(base, rest.clone(), theme.radius.card)
                .hover_depth(&hover)
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .items_center()
                        .gap(sp(8.))
                        .when(item.pinned || reveal, |this| this.pr(sp(ACTIONS_W)))
                        .when(!(item.pinned || reveal), |this| {
                            this.group_hover(CARD_GROUP, |s| s.pr(sp(ACTIONS_W)))
                        })
                        .child(kind_icon)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(base_t.size))
                                .line_height(px(base_t.line_height))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(c.fg)
                                .child(web_text(item.label.clone())),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(8.))
                        .top(px(10.))
                        .flex()
                        .gap(sp(2.))
                        .child(
                            action(
                                (card_id.clone(), "pin-button").into(),
                                IconName::Pin,
                                item.pinned,
                                item.pinned || reveal,
                                &pin,
                                move |window, cx| {
                                    if let Some(handler) = &pin_click {
                                        handler(&pin_id, next, window, cx);
                                    }
                                },
                                theme,
                            )
                            .debug_selector(move || format!("hz-context-pin-{pin_selector}")),
                        )
                        .child(
                            action(
                                (card_id, "remove-button").into(),
                                IconName::Close,
                                false,
                                reveal,
                                &remove,
                                move |window, cx| {
                                    if let Some(handler) = &remove_click {
                                        handler(&remove_id, window, cx);
                                    }
                                },
                                theme,
                            )
                            .debug_selector(move || format!("hz-context-remove-{remove_selector}")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .items_baseline()
                        .gap(sp(8.))
                        .text_size(px(sm.size))
                        .line_height(px(sm.line_height))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(c.fg_muted)
                                .child(web_text(item.detail.unwrap_or_default())),
                        )
                        .when_some(item.tokens, |this, tokens| {
                            this.child(
                                div()
                                    .flex_none()
                                    .font_family(theme.font.mono.clone())
                                    .text_size(px(xs.size))
                                    .line_height(px(xs.line_height))
                                    .font_features(tabular())
                                    .text_color(c.fg_subtle)
                                    .child(web_text(format_tokens(tokens as f64))),
                            )
                        }),
                )
        });

        let mut root = div().id(self.id).flex().gap(sp(8.)).p(sp(4.));
        root.style().refine(&self.style);
        match self.layout {
            // A vertical wheel over the row scrolls the page, as on the web (GPUI would turn it sideways).
            ContextTrayLayout::Row => root.overflow_x_scroll().restrict_scroll_to_axis(),
            ContextTrayLayout::Grid => root.flex_wrap(),
        }
        .children(cards.collect::<Vec<_>>())
    }
}
