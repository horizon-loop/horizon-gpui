//! The per-window overlay host: one stack of floating panels and modal layers, plus the toaster and tooltip slots.
//!
//! ```text
//!   gpui_base::Root ─ content (window_root's frame)
//!                   └ OverlayHost (Root plugin, rendered above the content)
//!                       layer 0  deferred · Anchored (floating)  or  full-window scrim + placed panel (modal)
//!                       layer 1  …  (opened later = painted above)
//!                       toaster  deferred · a window corner (above every layer, outside the stack)
//!                       tooltip  deferred · Anchored · pass-through (never takes the pointer)
//! ```
//!
//! **Behaviour owned here** (web Radix `DismissableLayer` / `FocusScope` / `Portal`):
//! - *Outside press*: one capture-phase mouse-down listener for the window. From the top layer down, every layer the
//!   press is outside of closes, until a layer that contains it (its panel, or an anchor passed to
//!   [`Overlay::keep_open_on`], the trigger that toggles it itself), a layer that does not close on outside presses,
//!   or a modal (which blocks everything below). The press still reaches what is under it unless a modal scrim covers
//!   it.
//! - *Escape* closes the top layer (key context `HzOverlays` on the root while anything is open; a focused text field
//!   with nothing to undo lets Escape through).
//! - *Focus*: opening focuses the overlay's focus handle (or the layer itself), remembering what had focus; closing
//!   gives focus back when it was inside the closed layers (or nowhere). Several layers closing at once restore what
//!   the lowest one remembered, never an intermediate closing panel.
//! - *Modal*: scrim, centre or side placement, gpui-base focus trap (gpui-base `Root` cycles Tab inside it).
//! - *Toaster* ([`mount_toaster`]): one view per window in a corner, painted above every layer and below the
//!   tooltip, but not in the stack: Escape and outside presses never close it, it never takes focus, and a press
//!   inside it is not "outside" for the layers (web Radix `ignoreToaster`), so dismissing a toast keeps an open
//!   popover open.
//!
//! **Performance**: content views are rendered by the host, which re-renders with the window root on every drawn
//! frame; the page's own cached panes are reused on overlay frames (highlight glide, hover), so keep overlay content
//! small. Nothing here requests frames.

use crate::sp;
use super::anchor::{Anchor, AnchorTarget, Anchored, Placement, Side};
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, AnyView, App, Context, DispatchPhase, Entity, FocusHandle, InteractiveElement, IntoElement,
    MouseDownEvent, ParentElement, Pixels, Point, Render, Styled, Task, WeakEntity, Window, actions, canvas, deferred,
    div, point, prelude::FluentBuilder, px,
};
use gpui_base::{FocusTrapElement, Root, RootPlugin};
use std::rc::Rc;
use std::time::{Duration, Instant};

actions!(horizon_overlay, [
    /// Closes the top overlay (bound to Escape while an overlay is open).
    DismissOverlay
]);

pub(super) const CONTEXT: &str = "HzOverlays";
/// Deferred paint priority of the first layer; gpui-base popups use 100, its dialogs 0.
const LAYER_PRIORITY: usize = 1_000;
const TOASTER_PRIORITY: usize = 50_000;
const TOOLTIP_PRIORITY: usize = 100_000;
/// The toaster's distance from the window edges (web `fixed bottom-4 right-4`).
const TOASTER_INSET: f32 = 16.;

/// Identifies an open overlay; returned by [`open`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OverlayId(u64);

/// Why an overlay closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    /// A press outside the layer (or on a modal's scrim).
    OutsidePress,
    Escape,
    /// [`close`] (a selection, a trigger toggle, a close button), or a layer below it closed.
    Programmatic,
}

/// Where a modal's panel sits on the scrim.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ModalPlacement {
    #[default]
    Center,
    /// Full width along the top edge (edge sheets).
    Top,
    Right,
    Bottom,
    Left,
    /// Centred horizontally at its own size, its top this fraction of the viewport height down (`0.18` = the web's
    /// `top-[18vh]` command palette).
    TopOffset(f32),
}

/// The window corner the toaster sits in (web Toaster `position`), 16px from the edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToasterCorner {
    #[default]
    BottomRight,
    TopRight,
    BottomLeft,
    TopCenter,
}

struct ToasterSlot {
    view: AnyView,
    corner: ToasterCorner,
    /// The view's painted bounds: presses inside are not outside presses.
    bounds: Anchor,
}

#[derive(Clone)]
enum Kind {
    Floating { target: AnchorTarget, placement: Placement },
    Modal { placement: ModalPlacement, scrim: bool },
}

type OnClose = Rc<dyn Fn(CloseReason, &mut Window, &mut App)>;

/// What to open: a content view and how it is placed and dismissed. Build with [`Overlay::anchored`],
/// [`Overlay::at`] or [`Overlay::modal`], then [`open`] it.
pub struct Overlay {
    kind: Kind,
    content: AnyView,
    focus: Option<FocusHandle>,
    take_focus: bool,
    close_on_outside_press: bool,
    close_on_escape: bool,
    keep_open_on: Vec<Anchor>,
    on_close: Option<OnClose>,
}

impl Overlay {
    fn new(kind: Kind, content: AnyView) -> Self {
        Overlay {
            kind,
            content,
            focus: None,
            take_focus: true,
            close_on_outside_press: true,
            close_on_escape: true,
            keep_open_on: Vec::new(),
            on_close: None,
        }
    }

    /// A floating panel beside `anchor` (bottom, start-aligned, 6px gap, 8px from the window edges by default).
    pub fn anchored(anchor: &Anchor, content: impl Into<AnyView>) -> Self {
        Self::new(Kind::Floating { target: AnchorTarget::Element(anchor.clone()), placement: Placement::default() }, content.into())
    }

    /// A floating panel with its top-left corner at a window point (context menus), flipping when it does not fit.
    pub fn at(position: Point<Pixels>, content: impl Into<AnyView>) -> Self {
        let placement = Placement { offset: 0., ..Placement::default() };
        Self::new(Kind::Floating { target: AnchorTarget::Point(position), placement }, content.into())
    }

    /// A modal layer: scrim over the window, the panel centred (or against an edge), focus trapped inside.
    pub fn modal(content: impl Into<AnyView>) -> Self {
        Self::new(Kind::Modal { placement: ModalPlacement::Center, scrim: true }, content.into())
    }

    /// Floating placement (side, align, offsets, window margin). Ignored by modals.
    pub fn placement(mut self, placement: Placement) -> Self {
        if let Kind::Floating { placement: slot, .. } = &mut self.kind {
            *slot = placement;
        }
        self
    }

    pub fn side(mut self, side: Side) -> Self {
        if let Kind::Floating { placement, .. } = &mut self.kind {
            placement.side = side;
        }
        self
    }

    /// Where a modal's panel sits. Ignored by floating panels.
    pub fn modal_placement(mut self, at: ModalPlacement) -> Self {
        if let Kind::Modal { placement, .. } = &mut self.kind {
            *placement = at;
        }
        self
    }

    /// A modal without the scrim fill (it still blocks the window).
    pub fn scrim(mut self, scrim: bool) -> Self {
        if let Kind::Modal { scrim: slot, .. } = &mut self.kind {
            *slot = scrim;
        }
        self
    }

    /// The handle focused when the overlay opens (a menu's list, a dialog's first field). Default: the layer.
    pub fn focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    /// Leave focus where it is when opening (hover-opened submenus, previews). Default: take focus.
    pub fn take_focus(mut self, take: bool) -> Self {
        self.take_focus = take;
        self
    }

    pub fn close_on_outside_press(mut self, close: bool) -> Self {
        self.close_on_outside_press = close;
        self
    }

    pub fn close_on_escape(mut self, close: bool) -> Self {
        self.close_on_escape = close;
        self
    }

    /// A press inside `anchor` is not "outside" (the trigger that toggles this overlay itself).
    pub fn keep_open_on(mut self, anchor: &Anchor) -> Self {
        self.keep_open_on.push(anchor.clone());
        self
    }

    /// Runs once after the overlay closed, for any reason, after focus was restored. May open or close overlays.
    pub fn on_close(mut self, listener: impl Fn(CloseReason, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(listener));
        self
    }
}

struct Layer {
    id: OverlayId,
    kind: Kind,
    content: AnyView,
    /// Tracked by the layer's own wrapper: "focus is inside this layer" is `own_focus.contains_focused`.
    own_focus: FocusHandle,
    restore: Option<FocusHandle>,
    close_on_outside_press: bool,
    close_on_escape: bool,
    keep_open_on: Vec<Anchor>,
    on_close: Option<OnClose>,
    /// The panel's painted bounds (the content wrapper), for outside presses.
    panel: Anchor,
}

impl Layer {
    fn contains(&self, position: Point<Pixels>) -> bool {
        self.panel.contains(position) || self.keep_open_on.iter().any(|anchor| anchor.contains(position))
    }

    fn is_modal(&self) -> bool {
        matches!(self.kind, Kind::Modal { .. })
    }
}

/// Builds a tooltip bubble (see [`super::tooltip`]).
pub(super) type TooltipBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

struct TooltipShown {
    anchor: Anchor,
    side: Side,
    build: TooltipBuilder,
}

#[derive(Default)]
struct TooltipSlot {
    shown: Option<TooltipShown>,
    pending: Option<(Anchor, Task<()>)>,
    /// When the last tooltip hid: another one within the skip window opens without the delay.
    hidden_at: Option<Instant>,
}

/// The window's overlay layers. A [`gpui_base::Root`] plugin registered by [`super::init`]; reach it through the
/// free functions of this module.
pub struct OverlayHost {
    this: WeakEntity<Self>,
    layers: Vec<Layer>,
    next_id: u64,
    tooltip: TooltipSlot,
    toaster: Option<ToasterSlot>,
}

impl OverlayHost {
    pub(super) fn build(_: &mut Window, cx: &mut Context<Self>) -> Self {
        OverlayHost {
            this: cx.weak_entity(),
            layers: Vec::new(),
            next_id: 0,
            tooltip: TooltipSlot::default(),
            toaster: None,
        }
    }

    /// The host of `window`, if its root is a [`gpui_base::Root`] built after [`super::init`].
    pub fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        window.root::<Root>().flatten()?.read(cx).plugin::<Self>()
    }

    /// Open overlays, bottom to top.
    pub fn ids(&self) -> impl Iterator<Item = OverlayId> + '_ {
        self.layers.iter().map(|layer| layer.id)
    }

    fn index(&self, id: OverlayId) -> Option<usize> {
        self.layers.iter().position(|layer| layer.id == id)
    }

    /// The lowest layer to close for a press at `position` (see the module docs), if any.
    fn outside_press(&self, position: Point<Pixels>) -> Option<usize> {
        if self.toaster.as_ref().is_some_and(|toaster| toaster.bounds.contains(position)) {
            return None;
        }
        let mut close_from = None;
        for (index, layer) in self.layers.iter().enumerate().rev() {
            if layer.contains(position) || !layer.close_on_outside_press {
                break;
            }
            close_from = Some(index);
            if layer.is_modal() {
                break;
            }
        }
        close_from
    }

    fn render_layer(&self, index: usize, layer: &Layer, window: &Window, cx: &App) -> AnyElement {
        let priority = LAYER_PRIORITY + index * 2;
        let wrapper = div().id(("hz-overlay", layer.id.0)).child(layer.content.clone());
        match &layer.kind {
            Kind::Floating { target, placement } => deferred(
                Anchored::new(target.clone(), *placement)
                    .child(layer.panel.track(wrapper.track_focus(&layer.own_focus))),
            )
            .with_priority(priority)
            .into_any_element(),
            Kind::Modal { placement, scrim } => {
                let viewport = window.viewport_size();
                let theme = cx.theme();
                let host = div()
                    .id(("hz-modal", layer.id.0))
                    .w(viewport.width)
                    .h(viewport.height)
                    .flex()
                    .map(|this| match placement {
                        ModalPlacement::Center => this.flex_row().items_center().justify_center(),
                        ModalPlacement::Right => this.flex_row().items_stretch().justify_end(),
                        ModalPlacement::Left => this.flex_row().items_stretch().justify_start(),
                        ModalPlacement::Top => this.flex_col().items_stretch().justify_start(),
                        ModalPlacement::Bottom => this.flex_col().items_stretch().justify_end(),
                        ModalPlacement::TopOffset(fraction) => {
                            this.flex_col().items_center().justify_start().pt(viewport.height * *fraction)
                        }
                    })
                    .child(div().absolute().inset_0().when(*scrim, |this| this.bg(theme.color.scrim)).occlude())
                    .child(layer.panel.track(wrapper.occlude()))
                    .focus_trap(("hz-modal-trap", layer.id.0), &layer.own_focus);
                deferred(gpui::anchored().position(point(px(0.), px(0.))).child(host))
                    .with_priority(priority)
                    .into_any_element()
            }
        }
    }

    fn render_toaster(toaster: &ToasterSlot, window: &Window) -> AnyElement {
        let viewport = window.viewport_size();
        // A window-size box without listeners takes no hitbox: only the toaster view's own elements take presses.
        let frame = div().w(viewport.width).h(viewport.height).flex().flex_col().p(sp(TOASTER_INSET)).map(|this| {
            match toaster.corner {
                ToasterCorner::BottomRight => this.justify_end().items_end(),
                ToasterCorner::TopRight => this.justify_start().items_end(),
                ToasterCorner::BottomLeft => this.justify_end().items_start(),
                ToasterCorner::TopCenter => this.justify_start().items_center(),
            }
        });
        let frame = frame.child(toaster.bounds.track(div().flex_none().child(toaster.view.clone())));
        deferred(gpui::anchored().position(point(px(0.), px(0.))).child(frame))
            .with_priority(TOASTER_PRIORITY)
            .into_any_element()
    }
}

impl Render for OverlayHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layers: Vec<AnyElement> =
            self.layers.iter().enumerate().map(|(index, layer)| self.render_layer(index, layer, window, cx)).collect();
        let tooltip = self.tooltip.shown.as_ref().map(|shown| {
            let placement = Placement { side: shown.side, align: super::anchor::Align::Center, offset: 6., ..Placement::default() };
            deferred(Anchored::new(shown.anchor.clone(), placement).pass_through().child((shown.build)(window, cx)))
                .with_priority(TOOLTIP_PRIORITY)
        });
        let toaster = self.toaster.as_ref().map(|toaster| Self::render_toaster(toaster, window));
        let host = self.this.clone();
        // Layers draw outside the window frame (gpui-base `Root` plugins sit beside it), so they get the frame's base
        // text style here; deferred draws keep the text style of where they were deferred.
        super::base_text_style(div().size_full(), cx.theme())
            .children(layers)
            .children(toaster)
            .children(tooltip)
            .when(!self.layers.is_empty(), |this| {
                this.child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            let host = host.clone();
                            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                                if phase != DispatchPhase::Capture {
                                    return;
                                }
                                let Some(host) = host.upgrade() else { return };
                                if let Some(from) = host.read(cx).outside_press(event.position) {
                                    close_from(&host, from, CloseReason::OutsidePress, window, cx);
                                }
                            });
                        },
                    )
                    .absolute()
                    .size_0(),
                )
            })
    }
}

impl RootPlugin for OverlayHost {
    fn decorate(&self, surface: AnyElement, _: &Root, _: &mut Window, _: &mut App) -> impl IntoElement {
        let host = self.this.clone();
        div().size_full().when(!self.layers.is_empty(), |this| {
            this.key_context(CONTEXT).on_action(move |_: &DismissOverlay, window, cx| {
                let Some(host) = host.upgrade() else { return };
                let top = host.read(cx).layers.last().map(|layer| (layer.close_on_escape, host.read(cx).layers.len() - 1));
                match top {
                    Some((true, index)) => close_from(&host, index, CloseReason::Escape, window, cx),
                    Some((false, _)) => {}
                    None => cx.propagate(),
                }
            })
        })
        .child(surface)
    }
}

/// Removes `from..` (cascading upwards), restores focus, then runs the close listeners top-down. Listeners run with
/// the host released, so they may open or close overlays.
fn close_from(host: &Entity<OverlayHost>, from: usize, reason: CloseReason, window: &mut Window, cx: &mut App) {
    let removed = host.update(cx, |host, cx| {
        if from >= host.layers.len() {
            return Vec::new();
        }
        cx.notify();
        host.layers.split_off(from)
    });
    let Some(lowest) = removed.first() else { return };
    let focus_inside = window.focused(cx).is_none_or(|_| removed.iter().any(|layer| layer.own_focus.contains_focused(window, cx)));
    if focus_inside && let Some(restore) = &lowest.restore {
        window.focus(restore, cx);
    }
    for (index, layer) in removed.iter().enumerate().rev() {
        if let Some(listener) = &layer.on_close {
            listener(if index == 0 { reason } else { CloseReason::Programmatic }, window, cx);
        }
    }
}

/// Opens `overlay` above every open overlay of `window`. Returns `None` when the window has no overlay host (its root
/// is not [`super::window_root`] / a gpui-base `Root` built after [`super::init`]).
pub fn open(overlay: Overlay, window: &mut Window, cx: &mut App) -> Option<OverlayId> {
    let host = OverlayHost::of(window, cx)?;
    let restore = window.focused(cx);
    let own_focus = cx.focus_handle();
    let target = overlay.focus.clone().unwrap_or_else(|| own_focus.clone());
    let id = host.update(cx, |host, cx| {
        let id = OverlayId(host.next_id);
        host.next_id += 1;
        host.layers.push(Layer {
            id,
            kind: overlay.kind,
            content: overlay.content,
            own_focus,
            restore,
            close_on_outside_press: overlay.close_on_outside_press,
            close_on_escape: overlay.close_on_escape,
            keep_open_on: overlay.keep_open_on,
            on_close: overlay.on_close,
            panel: Anchor::new(),
        });
        cx.notify();
        id
    });
    if overlay.take_focus {
        window.focus(&target, cx);
    }
    Some(id)
}

/// Closes `id` and every overlay opened above it. No-op when it is not open.
pub fn close(id: OverlayId, window: &mut Window, cx: &mut App) {
    let Some(host) = OverlayHost::of(window, cx) else { return };
    if let Some(index) = host.read(cx).index(id) {
        close_from(&host, index, CloseReason::Programmatic, window, cx);
    }
}

/// Closes every overlay of `window`.
pub fn close_all(window: &mut Window, cx: &mut App) {
    if let Some(host) = OverlayHost::of(window, cx) {
        close_from(&host, 0, CloseReason::Programmatic, window, cx);
    }
}

pub fn is_open(id: OverlayId, window: &Window, cx: &App) -> bool {
    OverlayHost::of(window, cx).is_some_and(|host| host.read(cx).index(id).is_some())
}

/// The open overlays of `window`, bottom to top.
pub fn open_ids(window: &Window, cx: &App) -> Vec<OverlayId> {
    OverlayHost::of(window, cx).map(|host| host.read(cx).ids().collect()).unwrap_or_default()
}

/// Shows `view` (a toast stack) in `corner` of `window`, replacing any toaster there; see the module docs for how it
/// differs from a layer. Returns `false` when the window has no overlay host.
pub fn mount_toaster(view: impl Into<AnyView>, corner: ToasterCorner, window: &mut Window, cx: &mut App) -> bool {
    let Some(host) = OverlayHost::of(window, cx) else { return false };
    let view = view.into();
    host.update(cx, |host, cx| {
        host.toaster = Some(ToasterSlot { view, corner, bounds: Anchor::new() });
        cx.notify();
    });
    true
}

/// Removes `window`'s toaster, if any.
pub fn unmount_toaster(window: &mut Window, cx: &mut App) {
    let Some(host) = OverlayHost::of(window, cx) else { return };
    host.update(cx, |host, cx| {
        if host.toaster.take().is_some() {
            cx.notify();
        }
    });
}

/// Web `Tooltip.Provider delayDuration={400} skipDelayDuration={200}`.
pub(super) const TOOLTIP_DELAY: Duration = Duration::from_millis(400);
pub(super) const TOOLTIP_SKIP: Duration = Duration::from_millis(200);

/// Shows a tooltip for `anchor` after `delay` (at once when another tooltip is showing or hid less than
/// [`TOOLTIP_SKIP`] ago). Replaces any other tooltip: one shows at a time.
pub(super) fn show_tooltip(anchor: &Anchor, side: Side, delay: Duration, build: TooltipBuilder, window: &mut Window, cx: &mut App) {
    let Some(host) = OverlayHost::of(window, cx) else { return };
    host.update(cx, |host, cx| {
        let slot = &mut host.tooltip;
        let warm = slot.shown.is_some() || slot.hidden_at.is_some_and(|at| at.elapsed() < TOOLTIP_SKIP);
        if warm || delay.is_zero() {
            slot.pending = None;
            slot.shown = Some(TooltipShown { anchor: anchor.clone(), side, build });
            cx.notify();
            return;
        }
        let shown = TooltipShown { anchor: anchor.clone(), side, build };
        let task = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |host, cx| {
                host.tooltip.pending = None;
                host.tooltip.shown = Some(shown);
                cx.notify();
            });
        });
        slot.pending = Some((anchor.clone(), task));
    });
}

/// Hides `anchor`'s tooltip, shown or pending.
pub(super) fn hide_tooltip(anchor: &Anchor, window: &mut Window, cx: &mut App) {
    let Some(host) = OverlayHost::of(window, cx) else { return };
    host.update(cx, |host, cx| {
        let slot = &mut host.tooltip;
        if slot.pending.as_ref().is_some_and(|(owner, _)| owner.same(anchor)) {
            slot.pending = None;
        }
        if slot.shown.as_ref().is_some_and(|shown| shown.anchor.same(anchor)) {
            slot.shown = None;
            slot.hidden_at = Some(Instant::now());
            cx.notify();
        }
    });
}

/// Whether `window` shows a tooltip right now.
pub fn tooltip_visible(window: &Window, cx: &App) -> bool {
    OverlayHost::of(window, cx).is_some_and(|host| host.read(cx).tooltip.shown.is_some())
}
