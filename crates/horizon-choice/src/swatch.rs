//! `ColorSwatchPicker` (web `inputs/ColorSwatchPicker.tsx`; GPUIX `inputs/ColorSwatchPicker.tsx`).
//!
//! **Controlled, stateless** radiogroup of categorical colour swatches: [`ColorSwatchPicker::value`] in,
//! [`ColorSwatchPicker::on_change`] out with the newly selected [`CatColor`] (the web value is the token name,
//! `"cat-1"`..`"cat-8"`: [`CatColor`] is that name as a type).
//!
//! Web look: `inline-flex flex-wrap items-center gap-2`; each swatch `size-5 rounded-full` in its `cat-N` fill;
//! selected = `ring-2 ring-hz-fg ring-offset-2 ring-offset-hz-surface` (a 2px `surface` gap, then a 2px `fg` ring);
//! keyboard focus = the 2px focus outline at `outline-offset-4` (outside the selection ring). Live hover
//! `brightness-[0.95]`, press `scale-90` (inside the fixed 20px slot). The static `state` applies to the selected
//! swatch. Disabled: 45%. The rings are absolute border layers, not spread shadows: a GPUI spread shadow keeps the
//! box's corner radius, so it would not stay round.
//!
//! Behaviour (Radix RadioGroup): roving focus, only the selected swatch (else the first) is a Tab stop; every arrow
//! key moves and selects (Right/Down forward, Left/Up back, wrapping), Home/End jump; click, Space or Enter select.

use horizon_core::sp;
use crate::look::{DISABLED, PRESSED, brightness, outline};
use gpui::{
    App, CursorStyle, ElementId, FocusHandle, IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role,
    SharedString, StyleRefinement, Styled, Toggled, Window, div, prelude::*, px,
};
use horizon_core::components::CatColor;
use horizon_core::interaction::{self, ControlState};
use horizon_core::ActiveTheme;
use std::rc::Rc;
use std::sync::Arc;

/// Swatch edge (web `size-5`) in px.
const SWATCH: f32 = 20.;

type ChangeHandler = Rc<dyn Fn(&CatColor, &mut Window, &mut App) + 'static>;

/// Web token name of a categorical colour (`"cat-3"`).
fn token(color: CatColor) -> &'static str {
    match color {
        CatColor::Cat1 => "cat-1",
        CatColor::Cat2 => "cat-2",
        CatColor::Cat3 => "cat-3",
        CatColor::Cat4 => "cat-4",
        CatColor::Cat5 => "cat-5",
        CatColor::Cat6 => "cat-6",
        CatColor::Cat7 => "cat-7",
        CatColor::Cat8 => "cat-8",
    }
}

/// Accessible names of the default hues (tokens: blue 256, violet 295, pink 350, orange 50, amber 85, green 150,
/// teal 195, slate 264).
fn default_name(color: CatColor) -> &'static str {
    match color {
        CatColor::Cat1 => "Blue",
        CatColor::Cat2 => "Violet",
        CatColor::Cat3 => "Pink",
        CatColor::Cat4 => "Orange",
        CatColor::Cat5 => "Amber",
        CatColor::Cat6 => "Green",
        CatColor::Cat7 => "Teal",
        CatColor::Cat8 => "Slate",
    }
}

#[derive(IntoElement)]
pub struct ColorSwatchPicker {
    id: ElementId,
    colors: Vec<CatColor>,
    labels: Vec<(CatColor, SharedString)>,
    value: Option<CatColor>,
    disabled: bool,
    state: Option<ControlState>,
    aria_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl ColorSwatchPicker {
    /// All eight categorical colours, nothing selected. `id` keys the swatches' focus handles: stable and unique.
    pub fn new(id: impl Into<ElementId>) -> Self {
        ColorSwatchPicker {
            id: id.into(),
            colors: CatColor::ALL.to_vec(),
            labels: Vec::new(),
            value: None,
            disabled: false,
            state: None,
            aria_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The swatches, in order (web `colors`).
    pub fn colors(mut self, colors: impl IntoIterator<Item = CatColor>) -> Self {
        self.colors = colors.into_iter().collect();
        self
    }

    /// Accessible names that override the defaults ("Blue", "Violet", ..).
    pub fn labels(mut self, labels: impl IntoIterator<Item = (CatColor, SharedString)>) -> Self {
        self.labels = labels.into_iter().collect();
        self
    }

    /// The selected colour (controlled).
    pub fn value(mut self, value: Option<CatColor>) -> Self {
        self.value = value;
        self
    }

    /// Faded to 45%, not focusable, no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A static hover, pressed or focused look on the selected swatch (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Accessible name of the group.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Called with the newly selected colour (click, Space/Enter, arrows, Home/End); never with the current one.
    pub fn on_change(mut self, handler: impl Fn(&CatColor, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for ColorSwatchPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ColorSwatchPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ColorSwatchPicker { id, colors, labels, value, disabled, state, aria_label, on_change, style } = self;
        let selected = value.and_then(|value| colors.iter().position(|&c| c == value));
        let stop = selected.unwrap_or(0);
        let focus: Vec<Option<interaction::Focus>> = colors
            .iter()
            .enumerate()
            .map(|(i, &color)| {
                (!disabled).then(|| {
                    let key = ElementId::NamedChild(Arc::new(id.clone()), token(color).into());
                    let focus = interaction::focus(&key, window, cx);
                    interaction::Focus { handle: focus.handle.tab_stop(i == stop), visible: focus.visible }
                })
            })
            .collect();
        let handles: Rc<[Option<FocusHandle>]> = focus.iter().map(|f| f.as_ref().map(|f| f.handle.clone())).collect();
        let fills: Vec<_> = colors.iter().map(|&color| color.color(cx)).collect();

        let on_key = on_change.clone().filter(|_| !disabled && !colors.is_empty()).map(|on_change| {
            let (colors, handles) = (colors.clone(), handles.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let n = colors.len();
                let at = handles.iter().position(|h| h.as_ref().is_some_and(|h| h.is_focused(window)));
                let from = at.or(selected).unwrap_or(0);
                let to = match event.keystroke.key.as_str() {
                    "right" | "down" => (from + 1) % n,
                    "left" | "up" => (from + n - 1) % n,
                    "home" => 0,
                    "end" => n - 1,
                    _ => return,
                };
                cx.stop_propagation();
                if let Some(handle) = &handles[to] {
                    window.focus(handle, cx);
                }
                if selected != Some(to) {
                    on_change(&colors[to], window, cx);
                }
            }
        });

        let theme = cx.theme();
        let (surface, fg, focus_ring) = (theme.color.surface, theme.color.fg, theme.color.focus_ring);
        let live = !disabled;
        let swatches = colors.iter().zip(fills).zip(focus).enumerate().map(|(i, ((&color, fill), focus))| {
            let is_selected = selected == Some(i);
            let state = state.filter(|_| is_selected);
            let scale = if state == Some(ControlState::Pressed) { PRESSED } else { 1. };
            let face = if state == Some(ControlState::Hover) { brightness(fill, 0.95) } else { fill };
            let name: SharedString = labels
                .iter()
                .find(|(c, _)| *c == color)
                .map(|(_, name)| name.clone())
                .unwrap_or_else(|| default_name(color).into());
            let focused = focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused);
            let radius = SWATCH / 2.;

            let mut circle = div()
                .id("swatch")
                .relative()
                .flex_none()
                .size(px(SWATCH * scale))
                .rounded_full()
                .bg(face)
                .when(disabled, |this| this.opacity(DISABLED))
                .when(is_selected, |this| {
                    this.child(outline(radius, 2., 2., surface)).child(outline(radius, 4., 2., fg))
                })
                .when(focused, |this| this.child(outline(radius, 6., 2., focus_ring)));
            if live && state.is_none() {
                let hover = brightness(fill, 0.95);
                circle = circle
                    .group_hover(token(color), move |style| style.bg(hover))
                    .group_active(token(color), |style| style.size(px(SWATCH * PRESSED)));
            }
            let on_select = on_change.clone().filter(|_| live && !is_selected);
            div()
                .id(token(color))
                .size(px(SWATCH))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .role(Role::RadioButton)
                .aria_label(name)
                .aria_toggled(if is_selected { Toggled::True } else { Toggled::False })
                .cursor(if disabled { CursorStyle::OperationNotAllowed } else { CursorStyle::PointingHand })
                .when(live, |this| this.group(token(color)))
                .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
                .when_some(on_select, |this, on_change| this.on_click(move |_, window, cx| on_change(&color, window, cx)))
                .child(circle)
        });

        let mut group = div()
            .id(id)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(sp(8.))
            .role(Role::RadioGroup)
            .when_some(aria_label, |this, label| this.aria_label(label))
            .when_some(on_key, |this, on_key| this.on_key_down(on_key));
        group.style().refine(&style);
        group.children(swatches)
    }
}
