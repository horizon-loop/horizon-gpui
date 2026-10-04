//! `Tooltip`: hover label with optional shortcut keys (web `overlays/Tooltip.tsx`, GPUIX port of the same).
//!
//! Look: `inline-flex items-center gap-2 rounded-hz-control bg-hz-tooltip px-2.5 py-1.5 text-hz-sm
//! text-hz-tooltip-fg shadow-hz-3`, keys in mono at 60%, 6px from the trigger, centred on it.
//!
//! Behaviour: the window's overlay host shows one tooltip at a time after the provider delay (400 ms), and at once
//! while another one shows or hid less than 200 ms ago (web `Tooltip.Provider delayDuration={400}
//! skipDelayDuration={200}`). It hides when the pointer leaves or presses the trigger. The bubble is a pass-through
//! deferred layer: it never takes the pointer, so it cannot steal its trigger's hover or a neighbour's click.
//! `open(true)` pins it open (stories, docs) without the host.
//!
//! gpui-base has `TooltipOverlay` with the same lifecycle, but its delays are fixed constants (500 ms show, 300 ms
//! grace) and its bubble placement goes through `Positioner` built at render time, so this is HorizonUI's own.

use super::anchor::{Align, Anchor, Anchored, Placement, Side};
use super::overlay::{TOOLTIP_DELAY, TooltipBuilder, hide_tooltip, show_tooltip};
use crate::components::text::exact_line_with;
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, deferred, div, px,
};
use std::rc::Rc;
use std::time::Duration;

/// Gap between trigger and bubble (web `sideOffset={6}`).
const OFFSET: f32 = 6.;

#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    content: SharedString,
    shortcut: Rc<[SharedString]>,
    side: Side,
    delay: Duration,
    open: Option<bool>,
    trigger: Option<AnyElement>,
}

impl Tooltip {
    /// A tooltip saying `content` over the trigger given with [`Tooltip::child`].
    pub fn new(id: impl Into<ElementId>, content: impl Into<SharedString>) -> Self {
        Tooltip {
            id: id.into(),
            content: content.into(),
            shortcut: Rc::from([]),
            side: Side::Top,
            delay: TOOLTIP_DELAY,
            open: None,
            trigger: None,
        }
    }

    /// Keys shown muted after the text, e.g. `["⌘", "R"]`.
    pub fn shortcut<S: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.shortcut = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Default: top.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Open delay; default the provider's 400 ms.
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Controlled: `true` pins the bubble open, `false` keeps it closed; unset, hover opens it.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// The trigger.
    pub fn child(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }
}

/// The bubble alone: `content` and muted `shortcut` keys on the tooltip fill. Labels are laid out at their exact
/// advance width (GPUI ceils text widths; the centred bubble would sit up to 1px off the web's).
pub fn tooltip_bubble(content: SharedString, shortcut: &[SharedString], window: &mut Window, cx: &App) -> gpui::AnyElement {
    let theme = cx.theme();
    let fg = theme.color.tooltip_fg;
    let depth = theme.depth.elevation_on(3, theme.oklch.tooltip);
    let radius = theme.radius.control;
    let sm = theme.text.sm;
    let mono = theme.font.mono.clone();
    let label = exact_line_with(content, sm.size, None, None, window);
    let keys = (!shortcut.is_empty()).then(|| {
        div().flex().flex_row().gap(px(2.)).font_family(mono.clone()).text_color(fg.opacity(0.6)).children(
            shortcut.iter().map(|key| exact_line_with(key.clone(), sm.size, Some(mono.clone()), None, window)),
        )
    });
    crate::surface::Surface::on(div().debug_selector(|| "hz-tooltip".into()), depth, radius)
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .py(px(6.))
        .text_color(fg)
        .text_size(px(sm.size))
        .line_height(px(sm.line_height))
        .child(label)
        .children(keys)
        .into_any_element()
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let anchor = Anchor::keyed((self.id.clone(), "hz-tooltip-anchor"), window, cx);
        let content = self.content;
        let shortcut = self.shortcut;
        let side = self.side;
        let delay = self.delay;
        let pinned = self.open == Some(true);
        let hover = self.open.is_none() && !content.is_empty();

        let build: TooltipBuilder = {
            let (content, shortcut) = (content.clone(), shortcut.clone());
            Rc::new(move |window, cx| tooltip_bubble(content.clone(), &shortcut, window, cx))
        };
        let placement = Placement { side, align: Align::Center, offset: OFFSET, ..Placement::default() };
        let pinned_bubble = pinned.then(|| {
            deferred(Anchored::new(anchor.clone(), placement).pass_through().child(build(window, cx))).with_priority(100_000)
        });

        // The anchor tracks the trigger, not the wrapper: a wrapper stretched by a column parent would centre the
        // bubble on the column.
        let trigger = self.trigger.map(|trigger| anchor.track(trigger));
        let wrapper = div().id(self.id).flex().flex_none().children(trigger).children(pinned_bubble);
        let wrapper = if hover {
            let (show_anchor, hide_anchor) = (anchor.clone(), anchor.clone());
            wrapper
                .on_hover(move |hovered, window, cx| {
                    if *hovered {
                        show_tooltip(&show_anchor, side, delay, build.clone(), window, cx);
                    } else {
                        hide_tooltip(&show_anchor, window, cx);
                    }
                })
                .on_any_mouse_down(move |_, window, cx| hide_tooltip(&hide_anchor, window, cx))
        } else {
            wrapper
        };
        wrapper
    }
}
