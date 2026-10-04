//! Interaction helpers every component reuses: keyboard focus with a focus-visible ring, keyboard activation, and the
//! static [`ControlState`] looks for mocks.
//!
//! - **Keyboard activation (Enter/Space)** is GPUI's own: a focused element with `.on_click` turns an unmodified
//!   Enter or Space key-up into a [`gpui::ClickEvent::Keyboard`] (gpui `elements/div.rs:3010-3075`). A control only
//!   needs `.track_focus(&focus.handle)` from [`focus`]; never re-implement key handling for activation.
//! - **Focus-visible**: [`Focus::visible`] is true when the element is focused and the last input was the keyboard
//!   (web `:focus-visible`). Paint the ring with [`crate::Surface::focus_ring`] (2px, 1px outside the edge) or
//!   [`focus_ring`] on a plain element. Focus changes refresh the window (gpui `Window::focus`), so reading it in
//!   `render` is current.
//! - **Pressed**: `.active(|style| ..)` on the interactive element (needs an id) or
//!   [`crate::Surface::active_depth`]; GPUI notifies the owning view on press and release.

use gpui::{App, Div, ElementId, FocusHandle, Hsla, Styled, Window, div, px};

/// A static interaction look for mocks and docs (web `state`, `ControlState`). Renders like the live state would.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ControlState {
    Hover,
    Pressed,
    Focused,
}

/// A control's keyboard focus: the handle to `track_focus` with, and whether to paint the focus ring.
#[derive(Clone)]
pub struct Focus {
    pub handle: FocusHandle,
    /// Focused from the keyboard (web `:focus-visible`).
    pub visible: bool,
}

/// The focus handle of the control with element id `id` (a tab stop), kept in keyed element state across frames,
/// and its focus-visible flag. Call it in the control's `render` with the id the control's interactive element uses.
/// The state entity never notifies, so the owning view's observation of it costs nothing.
pub fn focus(id: &ElementId, window: &mut Window, cx: &mut App) -> Focus {
    let handle = window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true)).read(cx).clone();
    let visible = handle.is_focused(window) && window.last_input_was_keyboard();
    Focus { handle, visible }
}

/// The web `hz-focus-ring` on a plain element (CSS `outline: 2px; outline-offset: 1px`): an absolute 2px ring 1px
/// outside the box, corners `radius + 3`. The element it goes in must be `relative`. Takes no hitbox.
pub fn focus_ring(radius: f32, color: Hsla) -> Div {
    let o = px(-3.);
    div().absolute().top(o).bottom(o).left(o).right(o).rounded(px(radius + 3.)).border(px(2.)).border_color(color)
}
