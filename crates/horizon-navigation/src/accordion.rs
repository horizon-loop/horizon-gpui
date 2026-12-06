//! `Accordion` (web `overlays/Accordion.tsx`; GPUIX `overlays/Accordion.tsx`): stacked disclosures whose content
//! slides open while the chevron turns 180 degrees.
//!
//! Headers: `min-h-10 px-3 py-2 text-hz-base font-medium text-hz-fg hover:bg-hz-hover-2`, a 16px `fg-muted` icon, the
//! title (truncates), `text-hz-sm fg-subtle` meta, a 16px `fg-subtle` chevron-down. Content: `px-3 pb-3 text-hz-md
//! text-hz-fg-muted`. `Plain` items sit on a hairline; `Card` items are `rounded-hz-card bg-hz-surface shadow-hz-1`
//! with `gap-2` (GPUI clips to rectangles, so the header's hover fill rounds its own corners instead of the card's
//! `overflow-hidden` clipping it).
//!
//! `Single` keeps at most one item open (Radix `collapsible`: the open one closes on a second press); `Multiple`
//! (default) toggles each independently. Open values: controlled (`value` + `on_value_change`) or uncontrolled
//! (`default_value`). Keys (Radix): headers are tab stops, Enter/Space toggle, Up/Down move focus between headers
//! (wrapping), Home/End jump to the first/last.

use horizon_core::sp;
use crate::disclosure::{self, HEADER_GROUP};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, FontWeight, IntoElement, KeyDownEvent, ParentElement, Refineable,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::*, px,
};
use horizon_core::components::text::web_text;
use horizon_core::components::{Icon, IconName, Text, TextSize};
use horizon_core::{ActiveTheme, interaction};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AccordionType {
    /// At most one item open.
    Single,
    #[default]
    Multiple,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AccordionVariant {
    /// Items on hairlines.
    #[default]
    Plain,
    /// Each item a raised card.
    Card,
}

/// One accordion item: a stable `value`, a title, the disclosed content and optional icon and meta.
pub struct AccordionItem {
    value: SharedString,
    title: SharedString,
    icon: Option<IconName>,
    meta: Option<SharedString>,
    content: Option<AnyElement>,
}

impl AccordionItem {
    pub fn new(value: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        AccordionItem { value: value.into(), title: title.into(), icon: None, meta: None, content: None }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Muted text at the end of the header.
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// The disclosed content (a string, or any element), in `text-hz-md fg-muted`.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }
}

type ValueHandler = Rc<dyn Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    items: Vec<AccordionItem>,
    kind: AccordionType,
    variant: AccordionVariant,
    value: Option<Vec<SharedString>>,
    default_value: Vec<SharedString>,
    on_value_change: Option<ValueHandler>,
    style: StyleRefinement,
}

impl Accordion {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Accordion {
            id: id.into(),
            items: Vec::new(),
            kind: AccordionType::Multiple,
            variant: AccordionVariant::Plain,
            value: None,
            default_value: Vec::new(),
            on_value_change: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = AccordionItem>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn item(mut self, item: AccordionItem) -> Self {
        self.items.push(item);
        self
    }

    /// `Single` or `Multiple` (web `type`).
    pub fn kind(mut self, kind: AccordionType) -> Self {
        self.kind = kind;
        self
    }

    pub fn variant(mut self, variant: AccordionVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Controlled open values; pair with [`Accordion::on_value_change`].
    pub fn value<S: Into<SharedString>>(mut self, value: impl IntoIterator<Item = S>) -> Self {
        self.value = Some(value.into_iter().map(Into::into).collect());
        self
    }

    /// Initially open values when uncontrolled.
    pub fn default_value<S: Into<SharedString>>(mut self, value: impl IntoIterator<Item = S>) -> Self {
        self.default_value = value.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the next open values after a header toggles.
    pub fn on_value_change(mut self, handler: impl Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Accordion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The open values after `value`'s header is pressed.
pub fn toggle_value(open: &[SharedString], value: &SharedString, kind: AccordionType) -> Vec<SharedString> {
    let was_open = open.contains(value);
    match (kind, was_open) {
        (AccordionType::Single, true) => Vec::new(),
        (AccordionType::Single, false) => vec![value.clone()],
        (AccordionType::Multiple, true) => open.iter().filter(|v| *v != value).cloned().collect(),
        (AccordionType::Multiple, false) => open.iter().cloned().chain([value.clone()]).collect(),
    }
}

/// Moves focus between headers for Up/Down/Home/End (Radix accordion keys).
fn move_focus(event: &KeyDownEvent, handles: &[FocusHandle], window: &mut Window, cx: &mut App) {
    if handles.is_empty() || event.keystroke.modifiers.modified() {
        return;
    }
    let Some(current) = handles.iter().position(|h| h.is_focused(window)) else { return };
    let last = handles.len() - 1;
    let next = match event.keystroke.key.as_str() {
        "down" => if current == last { 0 } else { current + 1 },
        "up" => if current == 0 { last } else { current - 1 },
        "home" => 0,
        "end" => last,
        _ => return,
    };
    window.focus(&handles[next], cx);
    cx.stop_propagation();
}

impl RenderOnce for Accordion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Accordion { id, items, kind, variant, value, default_value, on_value_change, style } = self;
        let state = window.use_keyed_state((id.clone(), "open"), cx, move |_, _| default_value);
        let controlled = value.is_some();
        let open: Vec<SharedString> = value.unwrap_or_else(|| state.read(cx).clone());

        // Everything that needs `window` / `&mut App` first, then the theme.
        let parts: Vec<_> = items
            .into_iter()
            .map(|item| {
                let header_id: ElementId = (id.clone(), item.value.clone()).into();
                let focus = interaction::focus(&header_id, window, cx);
                let is_open = open.contains(&item.value);
                let motion_id: ElementId = (header_id.clone(), "motion").into();
                let phase = disclosure::phase(motion_id, is_open, window, cx);
                (item, header_id, focus, phase)
            })
            .collect();
        let handles: Rc<[FocusHandle]> = parts.iter().map(|(_, _, focus, _)| focus.handle.clone()).collect();

        let theme = cx.theme();
        let c = theme.color;
        let card_radius = theme.radius.card;
        let (base, md) = (theme.text.base, theme.text.md);
        let card_depth = theme.depth.elevation[1].clone();
        let card = variant == AccordionVariant::Card;

        let open = Rc::new(open);
        let rows = parts.into_iter().map(|(item, header_id, focus, phase)| {
            let AccordionItem { value, title, icon, meta, content } = item;
            let content_visible = phase.content != disclosure::Expand::Hidden;
            let toggle = {
                let (state, open, value, on_value_change) = (state.clone(), open.clone(), value.clone(), on_value_change.clone());
                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                    let next = toggle_value(&open, &value, kind);
                    if !controlled {
                        let next = next.clone();
                        state.update(cx, |open, cx| {
                            *open = next;
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_value_change {
                        handler(&next, window, cx);
                    }
                }
            };
            let radius = if card { card_radius } else { 0. };
            let header = div()
                .id(header_id)
                .group(HEADER_GROUP)
                .relative()
                .flex()
                .items_center()
                .gap(sp(8.))
                .w_full()
                .min_h(sp(40.))
                .px(sp(12.))
                .py(sp(8.))
                .text_size(px(base.size))
                .line_height(px(base.line_height))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg)
                .cursor_pointer()
                .when(card, |this| {
                    let r = px(card_radius);
                    if content_visible { this.rounded_t(r) } else { this.rounded(r) }
                })
                .hover({
                    let fill = c.hover_2;
                    move |s| s.bg(fill)
                })
                .track_focus(&focus.handle)
                .on_click(toggle)
                .children(icon.map(|icon| Icon::new(icon).size(sp(16.)).color(c.fg_muted)))
                .child(div().flex_1().min_w_0().truncate().child(web_text(title)))
                .children(meta.map(|meta| {
                    Text::new(meta).size(TextSize::Sm).weight(FontWeight::NORMAL).color(c.fg_subtle)
                }))
                .child(disclosure::chevron(IconName::ChevronDown, 16., 180., phase.chevron).text_color(c.fg_subtle))
                .when(focus.visible, |this| this.child(interaction::focus_ring(radius, c.focus_ring)));
            let body = content.map(|content| {
                div()
                    .px(sp(12.))
                    .pb(sp(12.))
                    .text_size(px(md.size))
                    .line_height(px(md.line_height))
                    .text_color(c.fg_muted)
                    .child(content)
                    .into_any_element()
            });
            let item = div().flex().flex_col().child(header).children(phase.content(body));
            if card {
                horizon_core::Surface::on(item, card_depth.clone(), card_radius).into_any_element()
            } else {
                item.relative()
                    .child(div().absolute().left_0().right_0().bottom_0().h(px(1.)).bg(c.line))
                    .into_any_element()
            }
        });

        let mut root = div().flex().flex_col().when(card, |this| this.gap(sp(8.)));
        root.style().refine(&style);
        root.on_key_down(move |event, window, cx| move_focus(event, &handles, window, cx)).children(rows)
    }
}
