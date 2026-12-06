//! `SplitPane` (web `foundations/SplitPane.tsx`; GPUIX `foundations/SplitPane.tsx`).
//!
//! Two panes side by side ([`Orientation::Horizontal`]) or stacked ([`Orientation::Vertical`]) with a 1px `line`
//! divider and a 6px hit area (`-left-0.5 w-1.5`: 2px before the line, 4px after it); the line turns `accent` on hover,
//! keyboard focus and drag. `size` belongs to the [`SplitSide`] pane given to [`SplitPane::fixed`] (first by default);
//! the other pane fills the rest. Drag or arrow keys (16px; with `fixed = Second` the size moves against the arrow's
//! direction of growth), Home → `min`, End → `max`; every size is clamped to `min..=max`.
//! Non-bare panes: `min-h-0 min-w-0 overflow-auto text-hz-sm text-hz-fg-muted p-3`.
//! `bare`: unpadded, clipped flex panes (style the pane's child, e.g. `.flex_1()`) and a 6px transparent gap whose 2px
//! accent line shows on hover, focus and drag, with a focus ring on keyboard focus. `collapsed`: the fixed pane is
//! sized 0 and the divider is gone (the tree stays the same).
//!
//! Value flow (gpui-kit controlled-value recipe): [`SplitPane::size`] + [`SplitPane::on_size_change`] is
//! controlled (the owner stores the size and re-renders); without `size` the pane keeps its own size, starting at
//! [`SplitPane::default_size`], in keyed element state under its id, and still reports changes.
//!
//! Not gpui-base `resizable`: that is an N-panel group with its own `ResizableState` entity, proportional sizes
//! synced from layout in prepaint, a handle overlaid on the panel and no keyboard; it has no controlled single size, no
//! `fixed = Second`, no clamp to caller bounds. GPUI's own `on_drag` / `on_drag_move` refresh the whole window on every
//! mouse move while a drag is active (gpui `window.rs` `dispatch_mouse_event`), so the drag here captures the
//! pointer instead (`Window::capture_pointer`, like the web's `setPointerCapture`) and only the owning view
//! re-renders: through the keyed size state (uncontrolled) or the owner's `on_size_change` (controlled).
//!
//! Not ported: the web `animated` size transition (a layout animation re-lays out the whole split each frame; no
//! isolated view can contain that).

use crate::sp;
use crate::components::foundations::Orientation;
use crate::interaction;
use crate::theme::ActiveTheme;
use gpui::{
    AnyElement, App, CursorStyle, ElementId, Entity, HitboxBehavior, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Refineable, RenderOnce, Role,
    SharedString, StyleRefinement, Styled, Window, canvas, div, prelude::*, px,
};
use std::rc::Rc;
use std::sync::Arc;

/// Arrow-key step (px).
const STEP: f32 = 16.;
/// Hit area across the divider (`w-1.5`); also the bare gap.
const HIT: f32 = 6.;
/// The hit area starts this far before the 1px line (`-left-0.5`).
const HIT_LEAD: f32 = 2.;
/// Hover-group name of the divider's hit area (resolved to the nearest one, so nested split panes are fine).
const GROUP: &str = "hz-split-divider";

/// Which pane [`SplitPane::size`] belongs to (web `fixed`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SplitSide {
    #[default]
    First,
    Second,
}

type SizeHandler = Rc<dyn Fn(f32, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct SplitPane {
    id: ElementId,
    orientation: Orientation,
    size: Option<f32>,
    default_size: f32,
    on_size_change: Option<SizeHandler>,
    min: f32,
    max: f32,
    fixed: SplitSide,
    bare: bool,
    collapsed: bool,
    aria_label: Option<SharedString>,
    first: Option<AnyElement>,
    second: Option<AnyElement>,
    style: StyleRefinement,
}

impl SplitPane {
    /// `id` keys the divider (focus) and the uncontrolled size; keep it stable.
    pub fn new(id: impl Into<ElementId>) -> Self {
        SplitPane {
            id: id.into(),
            orientation: Orientation::Horizontal,
            size: None,
            default_size: 280.,
            on_size_change: None,
            min: 160.,
            max: 640.,
            fixed: SplitSide::First,
            bare: false,
            collapsed: false,
            aria_label: None,
            first: None,
            second: None,
            style: StyleRefinement::default(),
        }
    }

    /// `Horizontal` (default): panes side by side. `Vertical`: stacked.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Controlled size of the fixed pane in px (clamped to `min..=max` when drawn).
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Starting size when uncontrolled (default 280).
    pub fn default_size(mut self, size: f32) -> Self {
        self.default_size = size;
        self
    }

    /// Called with the clamped next size on every drag step, arrow, Home or End that changes it.
    pub fn on_size_change(mut self, f: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_size_change = Some(Rc::new(f));
        self
    }

    /// Default 160.
    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    /// Default 640.
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Which pane the size belongs to (default first).
    pub fn fixed(mut self, side: SplitSide) -> Self {
        self.fixed = side;
        self
    }

    /// Floating-panel layout: unpadded panes, a 6px transparent divider gap.
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    /// Hides the fixed pane (size 0) and the divider.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Accessible name of the divider (web `aria-label`), e.g. "Resize sidebar".
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub fn first(mut self, content: impl IntoElement) -> Self {
        self.first = Some(content.into_any_element());
        self
    }

    pub fn second(mut self, content: impl IntoElement) -> Self {
        self.second = Some(content.into_any_element());
        self
    }
}

impl Styled for SplitPane {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The uncontrolled size and the drag in progress, in keyed element state.
struct SplitState {
    size: f32,
    drag: Option<Drag>,
}

/// Pointer position along the axis and the size when the drag started.
#[derive(Clone, Copy)]
struct Drag {
    pos: f32,
    size: f32,
}

/// Everything the divider's listeners need to compute and report a new size.
struct Resize {
    state: Entity<SplitState>,
    controlled: Option<f32>,
    on_size_change: Option<SizeHandler>,
    min: f32,
    max: f32,
    /// +1 when the size belongs to the first pane, -1 for the second.
    sign: f32,
    horizontal: bool,
}

impl Resize {
    fn clamp(&self, n: f32) -> f32 {
        n.max(self.min).min(self.max)
    }

    /// The size as drawn (controlled value or own state, clamped), read live so events between frames compose.
    fn current(&self, cx: &App) -> f32 {
        self.clamp(self.controlled.unwrap_or_else(|| self.state.read(cx).size))
    }

    fn along(&self, position: Point<Pixels>) -> f32 {
        f32::from(if self.horizontal { position.x } else { position.y })
    }

    /// Clamps `next` and, if it differs from the current size, stores it (uncontrolled) and reports it.
    fn set(&self, next: f32, window: &mut Window, cx: &mut App) {
        let next = self.clamp(next);
        if next == self.current(cx) {
            return;
        }
        if self.controlled.is_none() {
            self.state.update(cx, |state, cx| {
                state.size = next;
                cx.notify();
            });
        }
        if let Some(f) = &self.on_size_change {
            f(next, window, cx);
        }
    }

    fn key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) {
        let current = self.current(cx);
        let next = match event.keystroke.key.as_str() {
            "right" | "down" => current + STEP * self.sign,
            "left" | "up" => current - STEP * self.sign,
            "home" => self.min,
            "end" => self.max,
            _ => return,
        };
        cx.stop_propagation();
        self.set(next, window, cx);
    }
}

fn part(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

impl RenderOnce for SplitPane {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let SplitPane {
            id, orientation, size, default_size, on_size_change, min, max, fixed, bare, collapsed, aria_label, first,
            second, style,
        } = self;
        let horizontal = orientation == Orientation::Horizontal;
        let focus = (!collapsed).then(|| interaction::focus(&id, window, cx));
        let state = window.use_keyed_state(part(&id, "split"), cx, |_, _| SplitState { size: default_size, drag: None });
        let resize = Rc::new(Resize {
            state: state.clone(),
            controlled: size,
            on_size_change,
            min,
            max,
            sign: if fixed == SplitSide::Second { -1. } else { 1. },
            horizontal,
        });
        let current = resize.current(cx);
        let dragging = state.read(cx).drag.is_some();
        let focus_visible = focus.as_ref().is_some_and(|focus| focus.visible);
        let sized = if collapsed { 0. } else { current };

        let theme = cx.theme();
        let c = &theme.color;
        let (accent, line, focus_ring) = (c.accent, c.line, c.focus_ring);
        let text = theme.text.sm;
        let fg_muted = c.fg_muted;

        let pane = |which: SplitSide, name: &'static str, content: Option<AnyElement>| {
            let base = div().id(part(&id, name)).min_w_0().min_h_0();
            let base = if bare {
                base.flex().when(!horizontal, |this| this.flex_col()).overflow_hidden()
            } else {
                base.overflow_scroll()
                    .p(sp(12.))
                    .text_size(px(text.size))
                    .line_height(px(text.line_height))
                    .text_color(fg_muted)
            };
            let base = if which == fixed {
                let base = base.flex_none();
                if horizontal { base.w(px(sized)) } else { base.h(px(sized)) }
            } else {
                base.flex_1()
            };
            base.children(content)
        };

        let mut root = div().relative().flex().size_full().min_w_0().min_h_0().when(!horizontal, |this| this.flex_col());
        root.style().refine(&style);
        let root = root.child(pane(SplitSide::First, "first", first));

        let Some(focus) = focus else {
            return root.child(pane(SplitSide::Second, "second", second));
        };

        // In-flow divider: the 1px line (bare: the 6px gap).
        let thickness = if bare { HIT } else { 1. };
        let lit = dragging || focus_visible;
        let divider = div()
            .flex_none()
            .map(|this| if horizontal { this.w(px(thickness)) } else { this.h(px(thickness)) })
            .when(!bare, |this| this.bg(if lit { accent } else { line }));

        // The hit area over the line, painted after both panes so their content never covers it.
        let (lead, inset) = if bare { (sized, sized) } else { (sized - HIT_LEAD, sized + 1. - (HIT - HIT_LEAD)) };
        let hit = div()
            .id(id.clone())
            .role(Role::Splitter)
            .aria_orientation(if horizontal { gpui::Orientation::Vertical } else { gpui::Orientation::Horizontal })
            .aria_numeric_value(current as f64)
            .aria_min_numeric_value(min as f64)
            .aria_max_numeric_value(max as f64)
            .when_some(aria_label, |this, label| this.aria_label(label))
            .group(GROUP)
            .absolute()
            .map(|this| {
                let this = if horizontal { this.top_0().bottom_0().w(px(HIT)) } else { this.left_0().right_0().h(px(HIT)) };
                match (fixed, horizontal) {
                    (SplitSide::First, true) => this.left(px(lead)),
                    (SplitSide::First, false) => this.top(px(lead)),
                    (SplitSide::Second, true) => this.right(px(inset)),
                    (SplitSide::Second, false) => this.bottom(px(inset)),
                }
            })
            .track_focus(&focus.handle)
            .on_key_down({
                let resize = resize.clone();
                move |event, window, cx| resize.key(event, window, cx)
            })
            .child(hover_line(horizontal, bare, lit, accent))
            .when(bare && focus_visible, |this| this.child(interaction::focus_ring(HIT / 2., focus_ring)))
            .child(pointer(resize, focus.handle, horizontal));

        root.child(divider).child(pane(SplitSide::Second, "second", second)).child(hit)
    }
}

/// The line the hit area lights on hover: over the 1px divider (accent on hover; the divider itself shows `lit`), or
/// bare, the 2px centred `rounded-full` accent line (shown on hover, focus and drag).
fn hover_line(horizontal: bool, bare: bool, lit: bool, accent: gpui::Hsla) -> impl IntoElement {
    let (offset, thickness) = if bare { (2., 2.) } else { (HIT_LEAD, 1.) };
    div()
        .id("line")
        .absolute()
        .map(|this| {
            if horizontal {
                this.top_0().bottom_0().left(px(offset)).w(px(thickness))
            } else {
                this.left_0().right_0().top(px(offset)).h(px(thickness))
            }
        })
        .when(bare, |this| this.rounded_full())
        .when(bare && lit, |this| this.bg(accent))
        .group_hover(GROUP, move |style| style.bg(accent))
}

/// Pointer handling for the hit area: mouse down focuses the divider, captures the pointer and starts a drag; moves
/// resize from the drag start; mouse up ends it. The resize cursor follows the captured pointer.
fn pointer(resize: Rc<Resize>, focus: gpui::FocusHandle, horizontal: bool) -> impl IntoElement {
    let cursor = if horizontal { CursorStyle::ResizeColumn } else { CursorStyle::ResizeRow };
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            window.set_cursor_style(cursor, &hitbox);
            window.on_mouse_event({
                let resize = resize.clone();
                move |event: &MouseDownEvent, phase, window, cx| {
                    if !phase.bubble() || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                        return;
                    }
                    window.capture_pointer(hitbox.id);
                    window.focus(&focus, cx);
                    let drag = Drag { pos: resize.along(event.position), size: resize.current(cx) };
                    resize.state.update(cx, |state, cx| {
                        state.drag = Some(drag);
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event({
                let resize = resize.clone();
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    if let Some(drag) = resize.state.read(cx).drag {
                        resize.set(drag.size + resize.sign * (resize.along(event.position) - drag.pos), window, cx);
                    }
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.bubble() && resize.state.read(cx).drag.is_some() {
                    resize.state.update(cx, |state, cx| {
                        state.drag = None;
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
    .size_full()
}
