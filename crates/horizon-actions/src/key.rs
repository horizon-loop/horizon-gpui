//! `Key` (web `actions/Key.tsx`; GPUIX `actions/Key.tsx`): the tactile toolbar key. A keycap (`hz-key`) with an
//! icon, a tooltip (its label, below) and an optional pulsing live dot.
//!
//! Web look: `h-hz-key w-hz-key` (40, density-aware) with an 18px icon, `sm` 30 with 15px; `rounded-hz-key` (12) or
//! `rounded-full`; text `fg` / `ai-2` / `danger` by tone. Hover tints the face (`hz-key` hover, never on a pressed
//! key); press and toggled-on paint `key-down` and sink 1px. The live dot is `hz-live-dot` 7px at `top-1 right-1`,
//! `live` (or `ai-2`) with a 2px 25% ring and an 8px 60% glow, pulsing (`hz-live` 2 s: opacity 1 → 0.5, scale 1 →
//! 0.8) in its own isolated view; nothing animates under reduced motion.
//!
//! A key is a toggle when any of `pressed`, `default_pressed` or `on_pressed_change` is set (web `isToggle`). Inside a
//! [`crate::Toolbar`] it takes the toolbar's size and joins its roving focus (arrow keys), and defaults to the round
//! [`KeyLook::Ghost`] look: no surface at rest, a toggled-on key is the one raised thumb in the tray (HorizonUI 1.1).

use horizon_core::sp;
use gpui::{
    Refineable, Animation, AnimationExt, App, BoxShadow, ClickEvent, Context, CursorStyle, ElementId, FocusHandle, Hsla,
    InteractiveElement, IntoElement, ParentElement, Render, RenderOnce, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, div, point, prelude::FluentBuilder, px,
};
use horizon_core::components::{Icon, IconName};
use horizon_core::depth::Depth;
use horizon_core::infra::anchor::Side;
use horizon_core::infra::tooltip::Tooltip;
use horizon_core::interaction::{self, ControlState, Focus};
use horizon_core::{ActiveTheme, Surface, motion};
use std::rc::Rc;
use std::time::Duration;

/// Keycap size (web `sm | md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeySize {
    Sm,
    #[default]
    Md,
}

impl KeySize {
    /// The keycap edge (`h-hz-key-sm` / `h-hz-key`), density-aware.
    pub fn edge(self, cx: &App) -> f32 {
        let space = &cx.theme().space;
        match self {
            KeySize::Sm => space.key_sm,
            KeySize::Md => space.key,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyShape {
    #[default]
    Square,
    Round,
}

/// How a key paints itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyLook {
    /// A keycap at rest; pressed and toggled-on keys sink into `key_down`. Standalone keys.
    #[default]
    Raised,
    /// No surface at rest; hover and press tint in place, a toggled-on key is raised (the `key` recipe, as the
    /// SegmentedControl thumb). The toolbar default.
    Ghost,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyTone {
    #[default]
    Default,
    Ai,
    Danger,
}

/// The live dot's colour (web `live={true | "ai"}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyLive {
    Live,
    Ai,
}

pub(crate) type PressedChange = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Key {
    id: ElementId,
    icon: Option<IconName>,
    label: Option<SharedString>,
    pressed: Option<bool>,
    default_pressed: Option<bool>,
    on_pressed_change: Option<PressedChange>,
    on_click: Option<ClickHandler>,
    live: Option<KeyLive>,
    pub(crate) size: Option<KeySize>,
    pub(crate) shape: Option<KeyShape>,
    pub(crate) look: Option<KeyLook>,
    tone: KeyTone,
    state: Option<ControlState>,
    pub(crate) disabled: bool,
    /// Set by a toolbar: the roving focus handle (a tab stop only while it is the toolbar's current item).
    pub(crate) focus: Option<FocusHandle>,
    style: StyleRefinement,
}

impl Key {
    pub fn new(id: impl Into<ElementId>, icon: IconName) -> Self {
        Key {
            id: id.into(),
            icon: Some(icon),
            label: None,
            pressed: None,
            default_pressed: None,
            on_pressed_change: None,
            on_click: None,
            live: None,
            size: None,
            shape: None,
            look: None,
            tone: KeyTone::Default,
            state: None,
            disabled: false,
            focus: None,
            style: StyleRefinement::default(),
        }
    }

    pub(crate) fn id(&self) -> &ElementId {
        &self.id
    }

    /// Accessible name and tooltip text (shown below the key).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Controlled toggle: the key shows `pressed`; clicks report the next value through `on_pressed_change`.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = Some(pressed);
        self
    }

    /// Uncontrolled toggle starting at `pressed`; the key keeps the value itself.
    pub fn default_pressed(mut self, pressed: bool) -> Self {
        self.default_pressed = Some(pressed);
        self
    }

    pub fn on_pressed_change(mut self, listener: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_pressed_change = Some(Rc::new(listener));
        self
    }

    /// Click, or Enter/Space while focused (after the toggle flipped, for toggle keys).
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The pulsing live dot, top right.
    pub fn live(mut self, live: KeyLive) -> Self {
        self.live = Some(live);
        self
    }

    /// Default: the toolbar's size, else `Md`.
    pub fn size(mut self, size: KeySize) -> Self {
        self.size = Some(size);
        self
    }

    /// Default: `Round` in a toolbar, else `Square`.
    pub fn shape(mut self, shape: KeyShape) -> Self {
        self.shape = Some(shape);
        self
    }

    /// Default: `Ghost` in a toolbar, else `Raised`.
    pub fn look(mut self, look: KeyLook) -> Self {
        self.look = Some(look);
        self
    }

    pub fn tone(mut self, tone: KeyTone) -> Self {
        self.tone = tone;
        self
    }

    /// Renders a hover, pressed or focused look statically (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Faded to 45%, no tooltip, no focus, no clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    fn is_toggle(&self) -> bool {
        self.pressed.is_some() || self.default_pressed.is_some() || self.on_pressed_change.is_some()
    }
}

impl Styled for Key {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A control's focus: the roving handle from a group, or its own tab stop.
pub(crate) fn control_focus(id: &ElementId, roving: Option<FocusHandle>, window: &mut Window, cx: &mut App) -> Focus {
    match roving {
        Some(handle) => {
            let visible = handle.is_focused(window) && window.last_input_was_keyboard();
            Focus { handle, visible }
        }
        None => interaction::focus(id, window, cx),
    }
}

/// A boolean the component keeps itself (uncontrolled toggles): keyed element state, which notifies the owning view
/// when it changes.
pub(crate) fn toggle_state(
    id: &ElementId,
    initial: bool,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<bool> {
    window.use_keyed_state(ElementId::from((id.clone(), "hz-pressed")), cx, |_, _| initial)
}

/// The click handler of a toggle: flips the value (in `own` when uncontrolled), reports it, then runs `on_click`.
pub(crate) fn toggle_click(
    on: bool,
    own: Option<gpui::Entity<bool>>,
    on_change: Option<PressedChange>,
    on_click: Option<ClickHandler>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let next = !on;
        if let Some(own) = &own {
            own.update(cx, |value, cx| {
                *value = next;
                cx.notify();
            });
        }
        if let Some(listener) = &on_change {
            listener(&next, window, cx);
        }
        if let Some(handler) = &on_click {
            handler(event, window, cx);
        }
    }
}

impl RenderOnce for Key {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_toggle = self.is_toggle();
        let Key {
            id, icon, label, pressed, default_pressed, on_pressed_change, on_click, live, size, shape, look, tone, state,
            disabled, focus, style,
        } = self;
        let size = size.unwrap_or_default();
        let shape = shape.unwrap_or_default();
        let ghost = look.unwrap_or_default() == KeyLook::Ghost;
        let edge = size.edge(cx);
        let focus = (!disabled).then(|| control_focus(&id, focus, window, cx));
        let own = (is_toggle && pressed.is_none()).then(|| toggle_state(&id, default_pressed.unwrap_or(false), window, cx));
        let on = pressed.unwrap_or_else(|| own.as_ref().is_some_and(|own| *own.read(cx)));
        let is_pressed = if is_toggle { on } else { state == Some(ControlState::Pressed) };
        let live_color = live.map(|live| {
            let c = &cx.theme().color;
            match live {
                KeyLive::Live => c.live,
                KeyLive::Ai => c.ai_2,
            }
        });
        let dot = live_color.map(|color| live_dot((id.clone(), "hz-live").into(), color, window, cx));

        let theme = cx.theme();
        let c = &theme.color;
        let radius = match shape {
            KeyShape::Square => theme.radius.key,
            KeyShape::Round => edge / 2.,
        };
        let fg = match tone {
            KeyTone::Default => c.fg,
            KeyTone::Ai => c.ai_2,
            KeyTone::Danger => c.danger,
        };
        // Ghost keys show a toggle's on state as the raised thumb, not as a sunken key.
        let selected = ghost && is_toggle && on;
        let live_styles = !disabled && state.is_none() && (ghost || !is_pressed);
        let focused = focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused);
        let handler = (!disabled).then(|| {
            if is_toggle {
                Rc::new(toggle_click(on, own, on_pressed_change, on_click)) as ClickHandler
            } else {
                on_click.unwrap_or_else(|| Rc::new(|_, _, _| {}))
            }
        });

        let base = div()
            .id(id.clone())
            // `hz-key:<id>`: the padding audit's handle on the painted box (test builds only; a no-op in release).
            .debug_selector(|| format!("hz-key:{id}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(edge))
            .text_color(fg)
            .when_some(label.clone(), |this, label| this.aria_label(label))
            .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
            .when(disabled, |this| this.cursor(CursorStyle::OperationNotAllowed))
            .when_some(handler, |this, handler| this.on_click(move |event, window, cx| handler(event, window, cx)));

        let depth = match (ghost, is_pressed) {
            (true, _) if selected => theme.depth.key.clone(),
            (true, _) => Depth::ghost(),
            (false, true) => theme.depth.key_down.clone(),
            (false, false) => theme.depth.key.clone(),
        };
        let static_wash = match state {
            Some(ControlState::Hover) if ghost || !is_pressed => Some(c.hover),
            Some(ControlState::Pressed) if ghost && !selected => Some(c.pressed),
            _ => None,
        };
        // A caller's definite height (ActionBar's 42px keys) is the surface height: the key-down shade fades over
        // px of it.
        let height = definite_px(style.size.height).unwrap_or(edge);
        let mut key = Surface::on(base, depth, radius)
            .height(height)
            .sunk(is_pressed && !ghost)
            .overlay(static_wash)
            .focus_ring(focused.then_some(c.focus_ring))
            .faded(disabled.then_some(0.45));
        key.style().refine(&style);
        if live_styles {
            key = if ghost {
                key.hover_overlay(c.hover).active_overlay(c.pressed)
            } else {
                key.hover_overlay(c.hover).active_depth(&theme.depth.key_down, true)
            };
        }
        let icon_px = match size {
            KeySize::Sm => 15.,
            KeySize::Md => 18.,
        };
        let key = key.children(icon.map(|icon| Icon::new(icon).size(px(icon_px)).color(fg))).children(dot);

        match label.filter(|_| !disabled) {
            Some(label) => Tooltip::new(ElementId::from((id, "hz-tip")), label).side(Side::Bottom).child(key).into_any_element(),
            None => key.into_any_element(),
        }
    }
}

/// A style length in px, when it is one.
pub(crate) fn definite_px(length: Option<gpui::Length>) -> Option<f32> {
    match length? {
        gpui::Length::Definite(gpui::DefiniteLength::Absolute(gpui::AbsoluteLength::Pixels(px))) => Some(px.into()),
        _ => None,
    }
}

/// The live dot (web `hz-live-dot`): a 7px cell at `top-1 right-1` holding the pulsing dot's isolated view.
fn live_dot(id: ElementId, color: Hsla, window: &mut Window, cx: &mut App) -> gpui::AnyElement {
    let style = {
        let mut style = StyleRefinement::default().absolute().top(px(4.)).right(px(4.)).size(sp(7.));
        style.flex_shrink = Some(0.);
        style
    };
    motion::isolated(id, style, window, cx, |_| LiveDot { color }, |view: &mut LiveDot| {
        let changed = view.color != color;
        view.color = color;
        changed
    })
}

struct LiveDot {
    color: Hsla,
}

/// `hz-live`: `0%, 100% { opacity 1, scale 1 } 50% { opacity .5, scale .8 }`, 2 s, ease-in-out, forever.
const PULSE: Duration = Duration::from_secs(2);

impl Render for LiveDot {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = self.color;
        let shadows = move |scale: f32| {
            vec![
                BoxShadow {
                    color: color.opacity(0.6),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(8. * scale),
                    spread_radius: px(0.),
                    inset: false,
                },
                BoxShadow {
                    color: color.opacity(0.25),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2. * scale),
                    inset: false,
                },
            ]
        };
        let dot = move |scale: f32| div().size(px(7. * scale)).flex_none().rounded_full().bg(color).shadow(shadows(scale));
        let cell = div().size_full().flex().items_center().justify_center();
        if motion::reduced(cx) {
            return cell.child(dot(1.)).into_any_element();
        }
        cell.child(
            div().size_full().flex().items_center().justify_center().with_animation(
                "hz-live",
                Animation::new(PULSE).repeat(),
                move |cell, t| {
                    // Each half eases in-out (CSS keyframe segments); ease-in-out is symmetric, so ease the triangle.
                    let k = gpui::ease_in_out(1. - (2. * t - 1.).abs());
                    cell.opacity(1. - 0.5 * k).child(dot(1. - 0.2 * k))
                },
            ),
        )
        .into_any_element()
    }
}
