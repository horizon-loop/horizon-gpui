//! `ToggleButton` (web `actions/ToggleButton.tsx` on Radix `Toggle`; GPUIX `actions/ToggleButton.tsx`): a ghost
//! [`Button`] that stays on. On paints the sunken ghost (`SELECTED_GHOST`: `bg-hz-key-down shadow-hz-key-down
//! text-hz-fg`, kept on hover and press), which is core `Button::selected` on the ghost variant.

use crate::key::{PressedChange, toggle_click, toggle_state};
use gpui::{App, ClickEvent, Corners, ElementId, IntoElement, Refineable, RenderOnce, SharedString, StyleRefinement, Styled, Window};
use horizon_core::components::{Button, ButtonVariant, IconName};
use horizon_core::interaction::ControlState;
use horizon_core::Size;
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ToggleButton {
    id: ElementId,
    label: SharedString,
    pressed: Option<bool>,
    default_pressed: bool,
    on_pressed_change: Option<PressedChange>,
    on_click: Option<ClickHandler>,
    leading: Option<IconName>,
    size: Size,
    state: Option<ControlState>,
    disabled: bool,
    corners: Option<Corners<bool>>,
    style: StyleRefinement,
}

impl ToggleButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        ToggleButton {
            id: id.into(),
            label: label.into(),
            pressed: None,
            default_pressed: false,
            on_pressed_change: None,
            on_click: None,
            leading: None,
            size: Size::Md,
            state: None,
            disabled: false,
            corners: None,
            style: StyleRefinement::default(),
        }
    }

    /// Controlled: shows `pressed`; clicks report the next value through `on_pressed_change`.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = Some(pressed);
        self
    }

    /// Uncontrolled initial value; the button keeps it.
    pub fn default_pressed(mut self, pressed: bool) -> Self {
        self.default_pressed = pressed;
        self
    }

    pub fn on_pressed_change(mut self, listener: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_pressed_change = Some(Rc::new(listener));
        self
    }

    /// Runs after the value flipped.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn leading(mut self, icon: IconName) -> Self {
        self.leading = Some(icon);
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Static hover, pressed or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Which corners keep the pill radius (attached [`crate::ButtonGroup`]s square the inner ones).
    pub fn corners(mut self, corners: Corners<bool>) -> Self {
        self.corners = Some(corners);
        self
    }

}

impl Styled for ToggleButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ToggleButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ToggleButton {
            id, label, pressed, default_pressed, on_pressed_change, on_click, leading, size, state, disabled, corners, style,
        } = self;
        let own = pressed.is_none().then(|| toggle_state(&id, default_pressed, window, cx));
        let on = pressed.unwrap_or_else(|| own.as_ref().is_some_and(|own| *own.read(cx)));
        let mut button = Button::new(id, label)
            .variant(ButtonVariant::Ghost)
            .size(size)
            .selected(on)
            .disabled(disabled)
            .on_click(toggle_click(on, own, on_pressed_change, on_click));
        if let Some(icon) = leading {
            button = button.leading(icon);
        }
        if let Some(state) = state {
            button = button.state(state);
        }
        if let Some(corners) = corners {
            button = button.corners(corners);
        }
        button.style().refine(&style);
        button
    }
}
