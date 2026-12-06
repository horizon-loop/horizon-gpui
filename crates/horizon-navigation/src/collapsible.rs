//! `Collapsible` (web `overlays/Collapsible.tsx`; GPUIX `overlays/Collapsible.tsx`): one disclosure, a header
//! button that shows or hides its content with a height transition.
//!
//! Variants (web `TRIGGER`): `Default` a 36px settings row (`rounded-hz-control px-2 text-hz-base font-medium`, hover
//! `hover-2` fill, `fg-subtle` 16px chevron); `Caps` a mono-caps group header (`h-hz-row px-2 text-hz-xs fg-subtle`,
//! tracked 0.12em, hairline below, hover `fg`, 12px chevron), the PropertyGrid group header; `Link` a small muted
//! inline toggle (`w-fit gap-1 rounded-hz-chip text-hz-sm fg-muted`, hover `fg`, 14px chevron), the ErrorCard
//! "Show details". The chevron points right and turns 90 degrees when open.
//!
//! Open state: controlled (`open` + `on_open_change`) or uncontrolled (`default_open`, kept in keyed element state).
//! The header is a tab stop; Enter/Space toggle it (GPUI keyboard clicks).

use horizon_core::sp;
use crate::disclosure::{self, HEADER_GROUP};
use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement, Refineable, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::{IconName, Text, TextSize};
use horizon_core::interaction;
use horizon_core::{ActiveTheme, components::text::{exact_line_with, web_text}};
use std::rc::Rc;

/// Web caps letter-spacing (`hz-caps`: 0.12em).
pub(crate) const CAPS_TRACKING: f32 = 0.12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CollapsibleVariant {
    /// A 36px settings row.
    #[default]
    Default,
    /// Mono-caps group header with a hairline (PropertyGrid).
    Caps,
    /// Small muted inline toggle (ErrorCard).
    Link,
}

pub(crate) type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;
type WrapTrigger = Box<dyn FnOnce(AnyElement, &mut Window, &mut App) -> AnyElement + 'static>;

enum Slot {
    Text(SharedString),
    Element(AnyElement),
}

#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    title: Option<Slot>,
    meta: Option<Slot>,
    variant: CollapsibleVariant,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenHandler>,
    wrap_trigger: Option<WrapTrigger>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Collapsible {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Collapsible {
            id: id.into(),
            title: None,
            meta: None,
            variant: CollapsibleVariant::Default,
            open: None,
            default_open: false,
            on_open_change: None,
            wrap_trigger: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(Slot::Text(title.into()));
        self
    }

    /// Any element as the title (takes the free width).
    pub fn title_element(mut self, title: impl IntoElement) -> Self {
        self.title = Some(Slot::Element(title.into_any_element()));
        self
    }

    /// Muted text at the end of the header (a count, a hint).
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(Slot::Text(meta.into()));
        self
    }

    pub fn meta_element(mut self, meta: impl IntoElement) -> Self {
        self.meta = Some(Slot::Element(meta.into_any_element()));
        self
    }

    pub fn variant(mut self, variant: CollapsibleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Controlled open state; pair with [`Collapsible::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Initial open state when uncontrolled.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called with the next open state on click, Enter or Space.
    pub fn on_open_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Wraps the header button, for hosts that need their own element around it (a table's header row).
    pub fn wrap_trigger(mut self, wrap: impl FnOnce(AnyElement, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.wrap_trigger = Some(Box::new(wrap));
        self
    }
}

impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Collapsible {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Muted trailing text in a disclosure header (`shrink-0 text-hz-sm font-normal text-hz-fg-subtle`).
fn meta(slot: Slot, cx: &App) -> AnyElement {
    match slot {
        Slot::Text(text) => Text::new(text)
            .size(TextSize::Sm)
            .weight(FontWeight::NORMAL)
            .color(cx.theme().color.fg_subtle)
            .into_any_element(),
        Slot::Element(element) => div().flex().flex_none().child(element).into_any_element(),
    }
}

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Collapsible { id, title, meta: meta_slot, variant, open, default_open, on_open_change, wrap_trigger, children, style } =
            self;
        let trigger_id: ElementId = (id.clone(), "trigger").into();
        let focus = interaction::focus(&trigger_id, window, cx);
        let state = window.use_keyed_state((id.clone(), "open"), cx, |_, _| default_open);
        let controlled = open.is_some();
        let is_open = open.unwrap_or(*state.read(cx));
        let phase = disclosure::phase((id.clone(), "motion").into(), is_open, window, cx);
        // Tracked caps label: one glyph cell per letter, so built here where `window` is free.
        let theme = cx.theme();
        let c = theme.color;
        let radius = match variant {
            CollapsibleVariant::Default => theme.radius.control,
            CollapsibleVariant::Caps => 0.,
            CollapsibleVariant::Link => theme.radius.chip,
        };
        let (rest_fg, hover_fg) = match variant {
            CollapsibleVariant::Default => (c.fg, c.fg),
            CollapsibleVariant::Caps => (c.fg_subtle, c.fg),
            CollapsibleVariant::Link => (c.fg_muted, c.fg),
        };
        let (chevron_size, chevron_fg) = match variant {
            CollapsibleVariant::Default => (16., c.fg_subtle),
            CollapsibleVariant::Caps => (12., rest_fg),
            CollapsibleVariant::Link => (14., rest_fg),
        };
        let (text, sm, row) = (theme.text, theme.text.sm, theme.space.row);
        let hover_fill = c.hover_2;
        let line = c.line;
        let focus_ring = c.focus_ring;

        let chevron = disclosure::chevron(IconName::ChevronRight, chevron_size, 90., phase.chevron)
            .text_color(chevron_fg)
            .when(variant != CollapsibleVariant::Default, |svg| svg.group_hover(HEADER_GROUP, move |s| s.text_color(hover_fg)));

        let title = title.map(|slot| match (variant, slot) {
            (CollapsibleVariant::Caps, Slot::Text(text)) => div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(Text::new(text).size(TextSize::Xs).caps().tracking(CAPS_TRACKING))
                .into_any_element(),
            (CollapsibleVariant::Link, Slot::Text(text)) => {
                exact_line_with(text, sm.size, None, None, window).into_any_element()
            }
            (_, Slot::Text(text)) => div().flex_1().min_w_0().truncate().child(web_text(text)).into_any_element(),
            (CollapsibleVariant::Link, Slot::Element(element)) => element,
            (_, Slot::Element(element)) => {
                div().flex().items_center().flex_1().min_w_0().child(element).into_any_element()
            }
        });

        let toggle = {
            let state = state.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                let next = !is_open;
                if !controlled {
                    state.update(cx, |open, cx| {
                        *open = next;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_open_change {
                    handler(&next, window, cx);
                }
            }
        };

        let trigger = div()
            .id(trigger_id)
            .group(HEADER_GROUP)
            .relative()
            .flex()
            .items_center()
            .gap(sp(8.))
            .rounded(px(radius))
            .text_color(rest_fg)
            .cursor_pointer()
            .track_focus(&focus.handle)
            .on_click(toggle)
            .map(|this| match variant {
                CollapsibleVariant::Default => this
                    .w_full()
                    .h(sp(36.))
                    .px(sp(8.))
                    .text_size(px(text.base.size))
                    .line_height(px(text.base.line_height))
                    .font_weight(FontWeight::MEDIUM)
                    .hover(move |s| s.bg(hover_fill)),
                CollapsibleVariant::Caps => this
                    .w_full()
                    .h(px(row))
                    .px(sp(8.))
                    .text_size(px(text.xs.size))
                    .line_height(px(text.xs.line_height))
                    .hover(move |s| s.text_color(hover_fg))
                    .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(line)),
                CollapsibleVariant::Link => this
                    .flex_none()
                    .self_start()
                    .gap(sp(4.))
                    .text_size(px(sm.size))
                    .line_height(px(sm.line_height))
                    .hover(move |s| s.text_color(hover_fg)),
            })
            .child(chevron)
            .children(title)
            .children(meta_slot.map(|slot| meta(slot, cx)))
            .when(focus.visible, |this| this.child(interaction::focus_ring(radius, focus_ring)))
            .into_any_element();
        let trigger = match wrap_trigger {
            Some(wrap) => wrap(trigger, window, cx),
            None => trigger,
        };

        let mut root = div().flex().flex_col();
        root.style().refine(&style);
        root.child(trigger).children(phase.content(children))
    }
}
