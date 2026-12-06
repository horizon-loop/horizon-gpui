//! `Popover`: an anchored panel opened from a trigger (web `overlays/Popover.tsx` on Radix Popover). The reference
//! for the overlay pattern every floating component copies (see `skills/horizon-gpui/references/infra.md`):
//!
//! 1. The trigger is wrapped in [`Anchor::track`]: its window bounds are recorded while it prepaints.
//! 2. Opening builds a small content **entity** and hands it to [`overlay::open`] with [`Overlay::anchored`]: the
//!    window's overlay host owns placement, outside-press and Escape dismissal, nesting and focus return.
//! 3. The open overlay's id lives in keyed element state; `on_close` clears it and reports the change, whatever
//!    closed it (selection, outside press, Escape, a toggle).
//!
//! Look: `bg-hz-overlay rounded-hz-card shadow-hz-3 p-3 text-hz-md`, 280px wide, 6px from the trigger. With
//! [`Popover::arrow`] a 14×7 pointer (Radix `Popover.Arrow`, `fill-hz-overlay`) on the edge facing the trigger, its
//! tip 8px from it.

use crate::sp;
use super::anchor::{Align, Anchor, Placement, Side};
use super::overlay::{self, Overlay, OverlayId};
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, PathBuilder, Pixels, Render, RenderOnce, StatefulInteractiveElement, Styled, Window, canvas, div,
    point,
    prelude::FluentBuilder, px,
};
use std::rc::Rc;

type ContentBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Web default content width.
const WIDTH: f32 = 280.;
/// Radix `Popover.Arrow width={14} height={7}`.
const ARROW_WIDTH: f32 = 14.;
const ARROW_HEIGHT: f32 = 7.;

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
    arrow: bool,
    initial_focus: InitialFocus,
    on_open_change: Option<OpenChange>,
}

/// What takes focus when a popover opens (Radix `FocusScope` autofocus / `onOpenAutoFocus`).
#[derive(Clone, Default)]
pub enum InitialFocus {
    /// The panel itself (keys reach the content, nothing inside is focused). Default.
    #[default]
    Panel,
    /// The first tab stop inside the panel, once it painted (Radix default: a confirm popover's first button, a
    /// filter popover's field). The panel when it has none.
    FirstTabStop,
    /// This handle (a [`super::field::TextField`]'s, say).
    Handle(FocusHandle),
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
        let arrow = self.arrow.then(|| self.anchor.clone());
        let focus = cx.focus_handle();
        let first_tab_stop = matches!(self.initial_focus, InitialFocus::FirstTabStop);
        let panel = cx.new(|_| PopoverPanel {
            content: self.content.clone(),
            width: self.width,
            arrow,
            focus: focus.clone(),
            focus_first: first_tab_stop,
        });
        let state = self.state.downgrade();
        let on_open_change = self.on_open_change.clone();
        let target = match &self.initial_focus {
            InitialFocus::Handle(handle) => handle.clone(),
            InitialFocus::Panel | InitialFocus::FirstTabStop => focus,
        };
        let overlay = Overlay::anchored(&self.anchor, panel)
            .placement(self.placement)
            .focus(&target)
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
    /// The trigger's anchor when the panel shows an arrow.
    arrow: Option<Anchor>,
    /// Tracked by the panel: focused on open, and "focus is inside" for [`InitialFocus::FirstTabStop`].
    focus: FocusHandle,
    /// [`InitialFocus::FirstTabStop`] still to apply (after the first frame the panel painted in).
    focus_first: bool,
}

impl Render for PopoverPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.focus_first) {
            // After this frame, whose tab stops then include the panel's: the panel is focused (the host focused
            // it on open) and painted after the page, so the next tab stop is the first one inside it.
            cx.defer_in(window, |panel, window, cx| {
                if !panel.focus.is_focused(window) {
                    return;
                }
                window.focus_next(cx);
                if !panel.focus.contains_focused(window, cx) {
                    window.focus(&panel.focus, cx);
                }
            });
        }
        let theme = cx.theme();
        let depth = theme.panels.overlay.clone();
        let text = theme.text.md;
        let (fill, radius) = (crate::theme::Panels::fill(&depth), theme.radius.card);
        let arrow = self.arrow.clone().map(|anchor| {
            // Painted from the panel's and the trigger's bounds of this frame (the panel prepaints after the
            // trigger), so the arrow follows a flipped or clamped panel with no state of its own.
            canvas(
                |_, _, _| {},
                move |panel, _, window, _| {
                    let Some(trigger) = anchor.bounds() else { return };
                    if let Some(path) = arrow_path(panel, trigger, radius) {
                        window.paint_path(path, fill);
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        });
        crate::surface::Surface::on(div().track_focus(&self.focus), depth, radius)
            .panel(true)
            .flex()
            .flex_col()
            .when_some(self.width, |this, width| this.w(px(width)))
            .p(sp(12.))
            .text_color(theme.color.fg)
            .text_size(px(text.size))
            .line_height(px(text.line_height))
            .child((self.content)(window, cx))
            .children(arrow)
    }
}

/// The arrow triangle: base on the panel edge facing `trigger`, apex [`ARROW_HEIGHT`] px out towards it, centred on
/// the trigger along that edge and kept clear of the panel's rounded corners. `None` when they overlap.
fn arrow_path(panel: Bounds<Pixels>, trigger: Bounds<Pixels>, radius: f32) -> Option<gpui::Path<Pixels>> {
    let (w, h) = (px(ARROW_WIDTH), px(ARROW_HEIGHT));
    let clamp_along = |center: Pixels, start: Pixels, end: Pixels| {
        let (lo, hi) = (start + px(radius), end - px(radius) - w);
        (center - w / 2.).min(hi).max(lo)
    };
    let mut builder = PathBuilder::fill();
    if trigger.bottom() <= panel.top() || trigger.top() >= panel.bottom() {
        let x = clamp_along(trigger.center().x, panel.left(), panel.right());
        let (edge, apex) =
            if trigger.bottom() <= panel.top() { (panel.top(), panel.top() - h) } else { (panel.bottom(), panel.bottom() + h) };
        builder.move_to(point(x, edge));
        builder.line_to(point(x + w / 2., apex));
        builder.line_to(point(x + w, edge));
    } else if trigger.right() <= panel.left() || trigger.left() >= panel.right() {
        let y = clamp_along(trigger.center().y, panel.top(), panel.bottom());
        let (edge, apex) =
            if trigger.right() <= panel.left() { (panel.left(), panel.left() - h) } else { (panel.right(), panel.right() + h) };
        builder.move_to(point(edge, y));
        builder.line_to(point(apex, y + w / 2.));
        builder.line_to(point(edge, y + w));
    } else {
        return None;
    }
    builder.close();
    builder.build().ok()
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
    arrow: bool,
    initial_focus: InitialFocus,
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
            arrow: false,
            initial_focus: InitialFocus::Panel,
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

    /// A 14×7 arrow on the panel edge facing the trigger, pointing at its centre; its tip 8px from the trigger, so
    /// the panel sits 15px away (web `arrow`: Radix `Popover.Arrow`, `sideOffset={8}` plus the arrow's height).
    pub fn arrow(mut self, arrow: bool) -> Self {
        self.arrow = arrow;
        self.placement.offset = if arrow { 8. + ARROW_HEIGHT } else { 6. };
        self
    }

    /// What takes focus when the panel opens (default the panel). Closing gives focus back to what had it, the
    /// trigger usually, when focus was inside the panel.
    pub fn initial_focus(mut self, focus: InitialFocus) -> Self {
        self.initial_focus = focus;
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
            arrow: self.arrow,
            initial_focus: self.initial_focus,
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn bounds(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn arrow_sits_on_the_edge_facing_the_trigger() {
        let panel = bounds(100., 100., 280., 200.);
        // Trigger to the left (side Right), centred at y 150: base on the left edge, apex 7px out.
        let path = arrow_path(panel, bounds(20., 130., 72., 40.), 14.).unwrap();
        assert_eq!(path.bounds, bounds(93., 143., 7., 14.));
        // Trigger above (side Bottom), centred at x 140.
        let path = arrow_path(panel, bounds(120., 50., 40., 42.), 14.).unwrap();
        assert_eq!(path.bounds, bounds(133., 93., 14., 7.));
        // Flipped above the trigger: the arrow moves to the bottom edge.
        let path = arrow_path(panel, bounds(120., 308., 40., 30.), 14.).unwrap();
        assert_eq!(path.bounds, bounds(133., 300., 14., 7.));
        // A trigger near a corner: kept `radius` px clear of it.
        let path = arrow_path(panel, bounds(0., 0., 10., 92.), 14.).unwrap();
        assert_eq!(path.bounds.origin.x, px(114.));
        // Overlapping: no arrow.
        assert!(arrow_path(panel, bounds(150., 150., 10., 10.), 14.).is_none());
    }
}
