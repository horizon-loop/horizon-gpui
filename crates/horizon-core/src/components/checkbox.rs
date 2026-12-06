//! `Checkbox` (web `inputs/Checkbox.tsx` + `inputs/choice.ts`; GPUIX `inputs/Checkbox.tsx`, `inputs/choice.tsx`).
//!
//! A controlled, stateless tri-state checkbox: the owner keeps the [`CheckedState`] and passes it to
//! [`Checkbox::checked`]; [`Checkbox::on_change`] reports the next state (unchecked / indeterminate → checked,
//! checked → unchecked, as Radix). The component never stores a second copy.
//!
//! Web look: a row `inline-flex items-start gap-2 text-hz-md text-hz-fg`; the box `size-4 mt-px rounded-hz-chip`,
//! off = `hz-well ring-1 ring-hz-line-strong` (the well recipe with a `line-strong` ring), on = the ink fill with
//! `text-hz-on-ink` and a 12px check (`M3.5 8.5 6.5 11.5 12.5 4.5`) or minus (`M4 8h8`), stroke 2, round. Label
//! beside it, description (`text-hz-sm text-hz-fg-subtle`) 2px under the label. Live hover: off darkens the well
//! 12% toward `fg` (`color-mix(in oklch)`), on brightens the fill 10% (`brightness-110`, sRGB multiply). Press
//! scales the box to 90% around its centre (`active:scale-90`): GPUI has no element transforms, so the box shrinks
//! to 14.4px inside its fixed 16px slot (radius and glyph scale with it), as GPUIX does; nothing around it moves.
//! Disabled fades the whole row to 45% (`opacity-45`, one layer on the web). GPUI has no group opacity, so each part
//! fades on its own: the box as one quad (`Surface::faded`, so its stacked shadows do not show through each other),
//! the text, and the glyph, which sits beside the box (not inside it) in an opaque colour pre-composited over the
//! theme canvas; on another backdrop it is off by 55% of the backdrop's difference from the canvas.
//!
//! Behaviour: the whole row is the hit target, the tab stop and the hover/press group (GPUIX `ChoiceRow`), so the
//! label toggles like the web `<label htmlFor>`. Deviation: the description and the 8px gap are part of the target
//! too (web: only the box and the label). Keyboard: Space toggles as on the web (Radix); Enter toggles too, because
//! GPUI clicks any focused element with `on_click` on Enter and Space (gpui `elements/div.rs:3010-3075`).
//!
//! Not ported: the 180ms stroke draw-in of the check mark (`stroke-dashoffset` transition); the glyph appears
//! static.

use crate::sp;
use crate::components::text::web_text;
use crate::color::{mix, over};
use crate::depth::{Depth, Paint};
use crate::interaction::{self, ControlState};
use crate::surface::Surface;
use crate::theme::ActiveTheme;
use gpui::{
    App, CursorStyle, ElementId, Hsla, IntoElement, ParentElement, Refineable, RenderOnce, Rgba, Role, SharedString,
    StyleRefinement, Styled, Toggled, Window, div, prelude::*, px, svg,
};

/// Asset path of the check mark glyph served by [`crate::Assets`].
pub const CHECK_SVG: &str = "horizon/checkbox-check.svg";
/// Asset path of the indeterminate (minus) glyph served by [`crate::Assets`].
pub const MINUS_SVG: &str = "horizon/checkbox-minus.svg";

/// Box edge (web `size-4`) and glyph edge (`size-3`) in px.
const BOX: f32 = 16.;
const GLYPH: f32 = 12.;
/// Web `scale-90` while pressed.
const PRESSED: f32 = 0.9;
/// Hover and press group of the row: the box follows the whole row's pointer state.
const GROUP: &str = "hz-checkbox";
/// Web `DISABLED` (`opacity-45`).
const DISABLED: f32 = 0.45;

/// Web `CheckedState` (`boolean | "indeterminate"`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CheckedState {
    #[default]
    Unchecked,
    Checked,
    /// A minus mark; the next click checks it.
    Indeterminate,
}

impl CheckedState {
    /// The state a click moves to: checked → unchecked, unchecked and indeterminate → checked.
    pub fn toggled(self) -> Self {
        match self {
            CheckedState::Checked => CheckedState::Unchecked,
            CheckedState::Unchecked | CheckedState::Indeterminate => CheckedState::Checked,
        }
    }
}

impl From<bool> for CheckedState {
    fn from(checked: bool) -> Self {
        if checked { CheckedState::Checked } else { CheckedState::Unchecked }
    }
}

type ChangeHandler = Box<dyn Fn(&CheckedState, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    checked: CheckedState,
    label: Option<SharedString>,
    description: Option<SharedString>,
    disabled: bool,
    state: Option<ControlState>,
    tab_stop: bool,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl Checkbox {
    /// Unchecked, no label. `id` is the row's element id and its focus key: stable and unique among siblings.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Checkbox {
            id: id.into(),
            checked: CheckedState::Unchecked,
            label: None,
            description: None,
            disabled: false,
            state: None,
            tab_stop: true,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The controlled value (`bool` converts).
    pub fn checked(mut self, checked: impl Into<CheckedState>) -> Self {
        self.checked = checked.into();
        self
    }

    /// The label beside the box (web children); clicking it toggles.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Secondary text under the label.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Whole row faded to 45%, not focusable, no changes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Renders a hover, pressed or focused look statically (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// `false`: no focus handle, not in the Tab order, still clickable (web `tabIndex={-1}`: rows of a list that
    /// owns focus, such as DataGrid row checkboxes). Default `true`.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Click (box or label), Space or Enter while focused: called with the next state. Not called while disabled.
    pub fn on_change(mut self, handler: impl Fn(&CheckedState, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Box::new(handler));
        self
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// `depth` with its face, inset shade and edges passed through `f` (ring and drops kept).
fn retint(depth: &Depth, f: impl Fn(Hsla) -> Hsla) -> Depth {
    let face = match depth.face {
        Paint::Solid(color) => Paint::Solid(f(color)),
        Paint::Vertical { top, bottom, end } => Paint::Vertical { top: f(top), bottom: f(bottom), end },
        Paint::Split { split, left, right } => {
            Paint::Split { split, left: (f(left.0), f(left.1)), right: (f(right.0), f(right.1)) }
        }
    };
    let mut inset = depth.inset;
    if let Some(inset) = inset.as_mut() {
        inset.color = f(inset.color);
    }
    Depth { face, inset, edge_top: f(depth.edge_top), edge_bottom: f(depth.edge_bottom), ..depth.clone() }
}

/// Applies `f` to the sRGB channels of `color`.
fn map_rgb(color: Hsla, f: impl Fn(f32, usize) -> f32) -> Hsla {
    let c = color.to_rgb();
    Rgba { r: f(c.r, 0).clamp(0., 1.), g: f(c.g, 1).clamp(0., 1.), b: f(c.b, 2).clamp(0., 1.), a: c.a }.into()
}

/// The hover look of the off box: the web swaps the well's background colour for `mix(well, fg, 12%)` under the same
/// inset shadows, so every colour painted over the face (inset shade, edges) moves by the same sRGB delta.
fn hovered_off(rest: &Depth, hover_face: Hsla) -> Depth {
    let Paint::Solid(face) = rest.face else { return rest.clone() };
    let (from, to) = (face.to_rgb(), hover_face.to_rgb());
    let delta = [to.r - from.r, to.g - from.g, to.b - from.b];
    retint(rest, |color| map_rgb(color, |channel, i| channel + delta[i]))
}

/// The face and box shadows of `depth` on a box `height` px tall, as [`Surface`] paints them (sunken recipes start
/// at the inset shade and reach the fill after `inset.size` px): for the live hover style, which swaps both.
fn painted(depth: &Depth, height: f32) -> (gpui::Background, Vec<gpui::BoxShadow>) {
    let face = match (depth.face, depth.inset) {
        (Paint::Solid(fill), Some(inset)) => {
            Paint::Vertical { top: inset.color, bottom: fill, end: (inset.size / (height - 2.)).min(1.) }
        }
        (face, _) => face,
    };
    let background = face.background().expect("checkbox faces are solid or vertical");
    (background, Depth { face, ..depth.clone() }.box_shadows())
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Checkbox { id, checked, label, description, disabled, state, tab_stop, on_change, style } = self;
        let focus = (!disabled && tab_stop).then(|| interaction::focus(&id, window, cx));
        let theme = cx.theme();
        let c = &theme.color;
        let on = checked != CheckedState::Unchecked;
        // Live hover/press styles only on an enabled box without a static state.
        let live = !disabled && state.is_none();

        let rest = if on { theme.depth.ink.clone() } else { Depth { ring: c.line_strong, ring_inset: false, ..theme.depth.well.clone() } };
        let hovered = if on {
            retint(&rest, |color| map_rgb(color, |channel, _| channel * 1.1))
        } else {
            hovered_off(&rest, mix(theme.oklch.well, theme.oklch.fg, 0.12).to_hsla())
        };
        let scale = if state == Some(ControlState::Pressed) { PRESSED } else { 1. };
        let radius = theme.radius.chip;
        let focus_ring = (focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused))
            .then_some(c.focus_ring);

        // Disabled: the web fades the row as one layer, so the glyph shows `on-ink` at 45% over the backdrop. GPUI
        // fades each primitive, which would put a 45% glyph over the 45% face (double-dimmed); instead the glyph sits
        // beside the faded box, opaque, pre-composited over the theme canvas (the usual backdrop).
        let glyph_color = if disabled {
            over(Rgba { a: DISABLED, ..c.on_ink.to_rgb() }, c.canvas.to_rgb()).into()
        } else {
            c.on_ink
        };
        let glyph = match checked {
            CheckedState::Unchecked => None,
            CheckedState::Checked => Some(CHECK_SVG),
            CheckedState::Indeterminate => Some(MINUS_SVG),
        }
        .map(|path| {
            let glyph = svg()
                .path(path)
                .id("glyph")
                .flex_none()
                .size(px(GLYPH * scale))
                .text_color(glyph_color)
                .when(live, |glyph| glyph.group_active(GROUP, |style| style.size(px(GLYPH * PRESSED))));
            div().absolute().inset_0().flex().items_center().justify_center().child(glyph)
        });

        let mut base = div().id("box").flex_none().w(px(BOX * scale));
        if live {
            let (background, shadows) = painted(&hovered, BOX);
            base = base.group_hover(GROUP, move |style| style.bg(background).shadow(shadows)).group_active(
                GROUP,
                move |style| style.size(px(BOX * PRESSED)).rounded(px(radius * PRESSED)),
            );
        }
        let depth = if state == Some(ControlState::Hover) { hovered } else { rest };
        let control = Surface::on(base, depth, radius * scale)
            .height(BOX * scale)
            .focus_ring(focus_ring)
            .faded(disabled.then_some(DISABLED));

        // Web `mt-px size-4 shrink-0`: a fixed slot, so a pressed (smaller) box stays centred and nothing moves.
        let slot = div()
            .relative()
            // web: mt-px
            .mt(sp(1.))
            .size(px(BOX))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(control)
            .children(glyph);

        let (md, sm) = (theme.text.md, theme.text.sm);
        let text = (label.is_some() || description.is_some()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(sp(2.))
                .min_w_0()
                .when(disabled, |this| this.opacity(DISABLED))
                .children(label.clone().map(web_text))
                .children(description.clone().map(|description| {
                    div()
                        .text_size(px(sm.size))
                        .line_height(px(sm.line_height))
                        .text_color(c.fg_subtle)
                        .child(web_text(description))
                }))
        });

        let mut row = div()
            .id(id)
            .flex()
            .items_start()
            .gap(sp(8.))
            .text_size(px(md.size))
            .line_height(px(md.line_height))
            .text_color(c.fg)
            .role(Role::CheckBox)
            .aria_toggled(match checked {
                CheckedState::Unchecked => Toggled::False,
                CheckedState::Checked => Toggled::True,
                CheckedState::Indeterminate => Toggled::Mixed,
            })
            .when_some(label, |this, label| this.aria_label(label))
            .when_some(description, |this, description| this.aria_description(description))
            .cursor(if disabled { CursorStyle::OperationNotAllowed } else { CursorStyle::PointingHand })
            .when(!disabled, |this| this.group(GROUP))
            .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
            .when_some(on_change.filter(|_| !disabled), |this, handler| {
                let next = checked.toggled();
                this.on_click(move |_, window, cx| handler(&next, window, cx))
            });
        row.style().refine(&style);
        row.child(slot).children(text)
    }
}
