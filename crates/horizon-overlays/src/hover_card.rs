//! `HoverCard` (web `overlays/HoverCard.tsx` on Radix HoverCard; GPUIX `overlays/HoverCard.tsx`): a rich preview
//! that opens after the pointer rests on its trigger (400 ms) or the trigger takes keyboard focus, and closes 150 ms
//! after the pointer left both the trigger and the card.
//!
//! Look: `bg-hz-overlay rounded-hz-card shadow-hz-3 w-[300px] p-4`, below the trigger (start-aligned, 8px gap).
//!
//! Overlay pattern of core's `Popover`: anchor + open overlay id in keyed state, the card an entity rendered by the
//! overlay host. The card never takes focus (a preview, not a dialog); Escape and outside presses close it. The
//! delays are timers, not frames: nothing draws while waiting.

use horizon_core::sp;
use gpui::{
    AnyElement, App, AppContext, Context, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, RenderOnce, StatefulInteractiveElement, Styled, Subscription, Task, Window, div, px,
};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::prelude::*;
use std::rc::Rc;
use std::time::Duration;

type ContentBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Web `closeDelay={150}`.
const CLOSE_DELAY: Duration = Duration::from_millis(150);
/// Web default `openDelay`.
const OPEN_DELAY: Duration = Duration::from_millis(400);
const WIDTH: f32 = 300.;

#[derive(Default, Clone, Copy)]
struct Holds {
    trigger: bool,
    card: bool,
    focus: bool,
}

impl Holds {
    fn any(self) -> bool {
        self.trigger || self.card || self.focus
    }
}

#[derive(Clone, Copy)]
enum Part {
    Trigger,
    Card,
    Focus,
}

struct HoverCardState {
    overlay: Option<OverlayId>,
    initialized: bool,
    holds: Holds,
    timer: Option<Task<()>>,
    focus: FocusHandle,
    _focus: [Subscription; 2],
    /// The latest open request: content, placement and listener of the most recent render.
    spec: Option<Spec>,
}

#[derive(Clone)]
struct Spec {
    anchor: Anchor,
    content: ContentBuilder,
    placement: Placement,
    open_delay: Duration,
    on_open_change: Option<OpenChange>,
}

impl HoverCardState {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let focus_in = cx.on_focus_in(&focus, window, |state, window, cx| {
            if window.last_input_was_keyboard() {
                state.hold(Part::Focus, true, window, cx);
            }
        });
        let focus_out = cx.on_focus_out(&focus, window, |state, _, window, cx| state.hold(Part::Focus, false, window, cx));
        HoverCardState {
            overlay: None,
            initialized: false,
            holds: Holds::default(),
            timer: None,
            focus,
            _focus: [focus_in, focus_out],
            spec: None,
        }
    }

    fn is_open(&self, window: &Window, cx: &App) -> bool {
        self.overlay.is_some_and(|id| overlay::is_open(id, window, cx))
    }

    fn hold(&mut self, part: Part, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        match part {
            Part::Trigger => self.holds.trigger = on,
            Part::Card => self.holds.card = on,
            Part::Focus => self.holds.focus = on,
        }
        let want = self.holds.any();
        self.timer = None;
        if want == self.is_open(window, cx) {
            return;
        }
        let delay = if want { self.spec.as_ref().map_or(OPEN_DELAY, |spec| spec.open_delay) } else { CLOSE_DELAY };
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update_in(cx, |state, window, cx| {
                state.timer = None;
                state.set_open(want, window, cx);
            });
        }));
    }

    fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        match (open, self.overlay) {
            (false, Some(id)) => overlay::close(id, window, cx),
            (true, current) if current.is_none_or(|id| !overlay::is_open(id, window, cx)) => self.open(window, cx),
            _ => {}
        }
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = self.spec.clone() else { return };
        let this = cx.entity().downgrade();
        let card = cx.new(|_| HoverCardPanel { content: spec.content.clone(), owner: this.clone() });
        let on_open_change = spec.on_open_change.clone();
        let layer = Overlay::anchored(&spec.anchor, card)
            .placement(spec.placement)
            .take_focus(false)
            .keep_open_on(&spec.anchor)
            .on_close(move |_, window, cx| {
                // The state may be the one closing it (its close timer): settle after this effect.
                let (this, on_open_change) = (this.clone(), on_open_change.clone());
                window.defer(cx, move |window, cx| {
                    let reopened = this
                        .update(cx, |state, cx| {
                            if state.overlay.is_some_and(|id| overlay::is_open(id, window, cx)) {
                                return true;
                            }
                            state.overlay = None;
                            state.holds = Holds::default();
                            state.timer = None;
                            cx.notify();
                            false
                        })
                        .unwrap_or(true);
                    if reopened {
                        return;
                    }
                    if let Some(listener) = &on_open_change {
                        listener(false, window, cx);
                    }
                });
            });
        self.overlay = overlay::open(layer, window, cx);
        cx.notify();
        if self.overlay.is_some()
            && let Some(listener) = &spec.on_open_change
        {
            listener(true, window, cx);
        }
    }
}

/// The card surface the overlay host renders.
struct HoverCardPanel {
    content: ContentBuilder,
    owner: gpui::WeakEntity<HoverCardState>,
}

impl Render for HoverCardPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = self.owner.clone();
        let content = (self.content)(window, cx);
        let theme = cx.theme();
        let md = theme.text.md;
        horizon_core::surface::Surface::on(
            div().id("hz-hover-card").debug_selector(|| "hz-hover-card".into()).on_hover(move |hovered, window, cx| {
                let _ = owner.update(cx, |state, cx| state.hold(Part::Card, *hovered, window, cx));
            }),
            theme.panels.overlay.clone(),
            theme.radius.card,
        )
        .panel(true)
        .flex()
        .flex_col()
        .w(px(WIDTH))
        .p(sp(16.))
        .text_color(theme.color.fg)
        .text_size(px(md.size))
        .line_height(px(md.line_height))
        .child(content)
    }
}

/// See the module docs.
///
/// ```ignore
/// HoverCard::new("svc", |_, cx| Text::new("Handles invoices…"))
///     .trigger(ResourceChip::new("payments-service"))
/// ```
#[derive(IntoElement)]
pub struct HoverCard {
    id: ElementId,
    trigger: Option<AnyElement>,
    content: ContentBuilder,
    side: Side,
    open_delay: Duration,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
}

impl HoverCard {
    /// A card showing `content`, rebuilt every frame the card renders.
    pub fn new<E: IntoElement>(id: impl Into<ElementId>, content: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        HoverCard {
            id: id.into(),
            trigger: None,
            content: Rc::new(move |window, cx| content(window, cx).into_any_element()),
            side: Side::Bottom,
            open_delay: OPEN_DELAY,
            open: None,
            default_open: false,
            on_open_change: None,
        }
    }

    /// The element that reveals the card on hover or keyboard focus.
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Delay before opening. Default 400 ms.
    pub fn open_delay(mut self, delay: Duration) -> Self {
        self.open_delay = delay;
        self
    }

    /// Controlled open state; pair with [`HoverCard::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }
}

impl RenderOnce for HoverCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let anchor = Anchor::keyed((self.id.clone(), "hz-hover-card-anchor"), window, cx);
        let state: Entity<HoverCardState> =
            window.use_keyed_state((self.id.clone(), "hz-hover-card"), cx, HoverCardState::new);
        let spec = Spec {
            anchor: anchor.clone(),
            content: self.content,
            placement: Placement { side: self.side, align: Align::Start, offset: 8., align_offset: 0., margin: 8. },
            open_delay: self.open_delay,
            on_open_change: self.on_open_change,
        };
        let (first, is_open, focus) = state.update(cx, |state, _| {
            state.spec = Some(spec);
            let first = !state.initialized;
            state.initialized = true;
            (first, state.overlay.is_some(), state.focus.clone())
        });
        let wanted = self.open.or((first && self.default_open).then_some(true));
        if let Some(open) = wanted.filter(|&open| open != is_open) {
            let state = state.clone();
            window.defer(cx, move |window, cx| state.update(cx, |state, cx| state.set_open(open, window, cx)));
        }

        let hover = state.downgrade();
        let trigger = div()
            .id(self.id)
            .flex()
            .flex_none()
            .track_focus(&focus)
            .on_hover(move |hovered, window, cx| {
                let _ = hover.update(cx, |state, cx| state.hold(Part::Trigger, *hovered, window, cx));
            })
            .children(self.trigger);
        anchor.track(trigger)
    }
}
