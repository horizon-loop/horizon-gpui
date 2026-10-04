//! `Popover`: an anchored panel opened from a trigger (web `overlays/Popover.tsx` on Radix Popover). The reference
//! for the overlay pattern every floating component copies (see `skills/horizon-gpui/references/infra.md`):
//!
//! 1. The trigger is wrapped in [`Anchor::track`]: its window bounds are recorded while it prepaints.
//! 2. Opening builds a small content **entity** and hands it to [`overlay::open`] with [`Overlay::anchored`]: the
//!    window's overlay host owns placement, outside-press and Escape dismissal, nesting and focus return.
//! 3. The open overlay's id lives in keyed element state; `on_close` clears it and reports the change, whatever
//!    closed it (selection, outside press, Escape, a toggle).
//!
//! Look: `bg-hz-overlay rounded-hz-card shadow-hz-3 p-3 text-hz-md`, 280px wide, 6px from the trigger.

use super::anchor::{Align, Anchor, Placement, Side};
use super::overlay::{self, Overlay, OverlayId};
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, AppContext, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    RenderOnce, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use std::rc::Rc;

type ContentBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Web default content width.
const WIDTH: f32 = 280.;

#[derive(Default)]
struct PopoverState {
    overlay: Option<OverlayId>,
    /// `default_open` applies once, on the first render.
    initialized: bool,
}

/// Opens and closes one popover; handed to [`Popover::trigger_with`] so a control's own activation (click, Enter,
/// Space) toggles it.
#[derive(Clone)]
pub struct PopoverToggle {
    state: Entity<PopoverState>,
    anchor: Anchor,
    content: ContentBuilder,
    placement: Placement,
    width: Option<f32>,
    on_open_change: Option<OpenChange>,
}

impl PopoverToggle {
    pub fn is_open(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).overlay.is_some_and(|id| overlay::is_open(id, window, cx))
    }

    pub fn toggle(&self, window: &mut Window, cx: &mut App) {
        self.set_open(!self.is_open(window, cx), window, cx);
    }

    pub fn set_open(&self, open: bool, window: &mut Window, cx: &mut App) {
        match (open, self.state.read(cx).overlay) {
            (false, Some(id)) => overlay::close(id, window, cx),
            (true, current) if current.is_none_or(|id| !overlay::is_open(id, window, cx)) => self.open(window, cx),
            _ => {}
        }
    }

    fn open(&self, window: &mut Window, cx: &mut App) {
        let panel = cx.new(|_| PopoverPanel { content: self.content.clone(), width: self.width });
        let state = self.state.downgrade();
        let on_open_change = self.on_open_change.clone();
        let overlay = Overlay::anchored(&self.anchor, panel)
            .placement(self.placement)
            .keep_open_on(&self.anchor)
            .on_close(move |_, window, cx| {
                let _ = state.update(cx, |state, cx| {
                    state.overlay = None;
                    cx.notify();
                });
                if let Some(listener) = &on_open_change {
                    listener(false, window, cx);
                }
            });
        let id = overlay::open(overlay, window, cx);
        self.state.update(cx, |state, cx| {
            state.overlay = id;
            cx.notify();
        });
        if let Some(listener) = &self.on_open_change {
            listener(true, window, cx);
        }
    }
}

/// The popover surface: renders the caller's content builder on the overlay fill.
struct PopoverPanel {
    content: ContentBuilder,
    width: Option<f32>,
}

impl Render for PopoverPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let depth = theme.depth.elevation[3].clone();
        let text = theme.text.md;
        crate::surface::surface(depth, theme.radius.card)
            .flex()
            .flex_col()
            .when_some(self.width, |this, width| this.w(px(width)))
            .p(px(12.))
            .text_color(theme.color.fg)
            .text_size(px(text.size))
            .line_height(px(text.line_height))
            .child((self.content)(window, cx))
    }
}

enum Trigger {
    Element(AnyElement),
    With(Box<dyn FnOnce(PopoverToggle) -> AnyElement>),
}

/// See the module docs.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: Option<Trigger>,
    content: ContentBuilder,
    placement: Placement,
    width: Option<f32>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
}

impl Popover {
    /// A popover whose panel shows `content`, rebuilt every frame the panel renders: read entities in it for live
    /// data.
    pub fn new<E: IntoElement>(id: impl Into<ElementId>, content: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Popover {
            id: id.into(),
            trigger: None,
            content: Rc::new(move |window, cx| content(window, cx).into_any_element()),
            placement: Placement { side: Side::Bottom, align: Align::Start, offset: 6., align_offset: 0., margin: 8. },
            width: Some(WIDTH),
            open: None,
            default_open: false,
            on_open_change: None,
        }
    }

    /// A trigger toggled by a click on it (pointer only; use [`Popover::trigger_with`] for keyboard-operable
    /// controls).
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(Trigger::Element(trigger.into_any_element()));
        self
    }

    /// A trigger built around the toggle: wire it to the control's own activation, e.g.
    /// `.trigger_with(|toggle| Button::new(..).on_click(move |_, w, cx| toggle.toggle(w, cx)))`.
    pub fn trigger_with<E: IntoElement>(mut self, build: impl FnOnce(PopoverToggle) -> E + 'static) -> Self {
        self.trigger = Some(Trigger::With(Box::new(move |toggle| build(toggle).into_any_element())));
        self
    }

    pub fn side(mut self, side: Side) -> Self {
        self.placement.side = side;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.placement.align = align;
        self
    }

    /// Content width in px; `None` shrink-wraps. Default 280.
    pub fn width(mut self, width: Option<f32>) -> Self {
        self.width = width;
        self
    }

    /// Controlled open state; pair with [`Popover::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Runs after the popover opened (`true`) or closed (`false`) for any reason.
    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let anchor = Anchor::keyed((self.id.clone(), "hz-popover-anchor"), window, cx);
        let state = window.use_keyed_state((self.id.clone(), "hz-popover"), cx, |_, _| PopoverState::default());
        let toggle = PopoverToggle {
            state: state.clone(),
            anchor: anchor.clone(),
            content: self.content,
            placement: self.placement,
            width: self.width,
            on_open_change: self.on_open_change,
        };

        // Controlled and default-open state is applied after this frame: the trigger has bounds once it painted,
        // and the overlay host must not be updated while the window root renders.
        let first = !state.read(cx).initialized;
        let wanted = self.open.or((first && self.default_open).then_some(true));
        if first {
            state.update(cx, |state, _| state.initialized = true);
        }
        let is_open = state.read(cx).overlay.is_some();
        if let Some(open) = wanted.filter(|&open| open != is_open) {
            let toggle = toggle.clone();
            window.defer(cx, move |window, cx| toggle.set_open(open, window, cx));
        }

        let trigger = match self.trigger {
            Some(Trigger::Element(element)) => {
                let toggle = toggle.clone();
                div()
                    .id(self.id)
                    .flex()
                    .flex_none()
                    .on_click(move |_, window, cx| toggle.toggle(window, cx))
                    .child(element)
                    .into_any_element()
            }
            Some(Trigger::With(build)) => div().id(self.id).flex().flex_none().child(build(toggle)).into_any_element(),
            None => div().into_any_element(),
        };
        anchor.track(trigger)
    }
}
