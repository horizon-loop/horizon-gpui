//! `Radio` and `RadioGroup` (web `inputs/Radio.tsx` + `inputs/choice.ts`; GPUIX `inputs/Radio.tsx`).
//!
//! **Controlled, stateless.** The owner keeps the selected value and passes it to [`RadioGroup::value`];
//! [`RadioGroup::on_change`] reports the value a click, Space/Enter or an arrow key selects (never the current one).
//! A [`Radio`] outside a group is a single radio with [`Radio::checked`] and [`Radio::on_select`].
//!
//! Web look: each item is a row `inline-flex items-start gap-2 text-hz-md text-hz-fg`; the radio `size-4 mt-px
//! rounded-full`, off = `hz-well ring-1 ring-hz-line-strong`, on = the ink fill (`bg-hz-ink-fill shadow-hz-fill`)
//! with a 6px `on-ink` dot that springs in (`scale-0` → `scale-100`, 180ms `--hz-ease-spring`). Label beside it,
//! description (`text-hz-sm text-hz-fg-subtle`) 2px under the label. Live hover: off darkens the well 12% toward
//! `fg`, on brightens the fill 10%; press scales the radio to 90% (inside its fixed 16px slot: nothing moves).
//! Group: vertical `flex-col gap-3`, horizontal `flex-row flex-wrap gap-x-6 gap-y-3`. Disabled: 45% (each part
//! fades on its own, see `look::faded_shadows`; the dot is pre-composited over the canvas, as Checkbox's glyph).
//!
//! Behaviour (Radix RadioGroup): the whole row is the hit target and the focus target (GPUIX `ChoiceRow`), so the
//! label selects like the web `<label htmlFor>`. Roving focus: only the selected enabled radio is a Tab stop (the
//! first enabled one when nothing is selected); arrow keys along the orientation (Up/Down vertical, Left/Right
//! horizontal, wrapping, skipping disabled radios) and Home/End move focus and select.
//!
//! The dot's spring runs in a tiny isolated view per radio (frames only during the 180ms after a change, none with
//! reduced motion), so a selection change does not re-render the page for its animation frames.

use horizon_core::sp;
use crate::look::{
    DISABLED, PRESSED, Tween, brightened, faded_over, faded_shadows, off_hover, off_shadows, painted,
};
use gpui::{
    App, Context, CursorStyle, ElementId, FocusHandle, Hsla, IntoElement, KeyDownEvent, ParentElement, RenderOnce,
    Role, SharedString, Stateful, StyleRefinement, Styled, Toggled, Window, div, prelude::*, px, relative,
};
use horizon_core::components::Orientation;
use horizon_core::components::text::web_text;
use horizon_core::interaction::{self, ControlState};
use horizon_core::{ActiveTheme, motion};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Radio edge (web `size-4`) and dot edge (`size-1.5`) in px.
const BOX: f32 = 16.;
const DOT: f32 = 6.;
/// The dot's spring (`duration-[180ms]`).
const DOT_SPRING: Duration = Duration::from_millis(180);
/// Hover and press group of a row: the radio follows the whole row's pointer state.
const GROUP: &str = "hz-radio";

type SelectHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;

/// One radio with its label. Inside a [`RadioGroup`] the group decides `checked`, focus and selection; alone it is
/// controlled with [`Radio::checked`] and [`Radio::on_select`].
#[derive(IntoElement)]
pub struct Radio {
    value: SharedString,
    label: Option<SharedString>,
    description: Option<SharedString>,
    disabled: bool,
    state: Option<ControlState>,
    checked: bool,
    on_select: Option<SelectHandler>,
    style: StyleRefinement,
}

impl Radio {
    /// An unchecked radio for `value`. The value is also the row's element id and focus key: unique among siblings.
    pub fn new(value: impl Into<SharedString>) -> Self {
        Radio {
            value: value.into(),
            label: None,
            description: None,
            disabled: false,
            state: None,
            checked: false,
            on_select: None,
            style: StyleRefinement::default(),
        }
    }

    /// The label beside the radio (web children); clicking it selects.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Secondary text under the label.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Faded to 45%, not focusable, not selectable (arrow keys skip it in a group).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Renders a hover, pressed or focused look statically (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Standalone radios only (a group overrides it): the controlled checked state.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Standalone radios only: click, Space or Enter on an unchecked radio. Not called while disabled or checked.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for Radio {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the owner (a group or the radio itself) decided for one rendered radio.
struct ItemCx {
    checked: bool,
    disabled: bool,
    focus: Option<interaction::Focus>,
    /// Keys the dot's animated view: unique in the window scope the radio renders in.
    key: ElementId,
    on_select: Option<SelectHandler>,
}

/// The dot's isolated view: a 6px circle scaled by a spring, sized relative to the radio so a pressed (smaller)
/// radio shrinks it too.
struct RadioDot {
    scale: Tween,
    color: Hsla,
}

impl Render for RadioDot {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (scale, moving) = self.scale.sample();
        if moving {
            window.request_animation_frame();
        }
        let dot = (scale > 0.).then(|| {
            div().flex_none().size(relative(DOT / BOX * scale)).rounded_full().bg(self.color)
        });
        div().size_full().flex().items_center().justify_center().children(dot)
    }
}

fn render_item(item: Radio, cx_item: ItemCx, window: &mut Window, cx: &mut App) -> Stateful<gpui::Div> {
    let Radio { value, label, description, state, style, .. } = item;
    let ItemCx { checked, disabled, focus, key, on_select } = cx_item;
    let animate = !motion::reduced(cx);
    let theme = cx.theme();
    let c = &theme.color;
    let live = !disabled && state.is_none();
    let scale = if state == Some(ControlState::Pressed) { PRESSED } else { 1. };

    let ink = &theme.depth.ink;
    let faded = disabled.then_some(c.canvas);
    let (rest_bg, rest_shadows, hover_bg, hover_shadows) = if checked {
        let (bg, shadows) = painted(ink, faded);
        let (hover_bg, hover_shadows) = painted(&brightened(ink, 1.1), None);
        (bg, shadows, hover_bg, hover_shadows)
    } else if let Some(canvas) = faded {
        (faded_over(c.well, canvas).into(), faded_shadows(off_shadows(theme)), c.well.into(), Vec::new())
    } else {
        let shadows = off_shadows(theme);
        (c.well.into(), shadows.clone(), off_hover(theme).into(), shadows)
    };
    let (bg, shadows) =
        if state == Some(ControlState::Hover) { (hover_bg, hover_shadows.clone()) } else { (rest_bg, rest_shadows) };
    // Disabled: opaque faces (see `look::faded_shadows`), so the dot is pre-composited too and nothing fades twice.
    let dot_color = faded.map_or(c.on_ink, |canvas| faded_over(c.on_ink, canvas));
    let focus_ring = (focus.as_ref().is_some_and(|f| f.visible) || state == Some(ControlState::Focused))
        .then(|| interaction::focus_ring(BOX / 2., c.focus_ring));
    let (md, sm, fg, fg_subtle) = (theme.text.md, theme.text.sm, c.fg, c.fg_subtle);

    let target = if checked { 1. } else { 0. };
    let dot = motion::isolated(
        ElementId::NamedChild(Arc::new(key), "dot".into()),
        StyleRefinement::default().absolute().inset_0(),
        window,
        cx,
        |_| RadioDot { scale: Tween::at(target, DOT_SPRING), color: dot_color },
        |view: &mut RadioDot| {
            let changed = view.scale.target() != target || view.color != dot_color;
            view.scale.set(target, animate);
            view.color = dot_color;
            changed
        },
    );

    let mut control = div()
        .id("radio")
        .relative()
        .flex_none()
        .size(px(BOX * scale))
        .rounded_full()
        .bg(bg)
        .shadow(shadows)
        .child(dot)
        .children(focus_ring);
    if live {
        control = control
            .group_hover(GROUP, move |style| style.bg(hover_bg).shadow(hover_shadows))
            .group_active(GROUP, |style| style.size(px(BOX * PRESSED)));
    }
    // Web `mt-px size-4 shrink-0`: a fixed slot, so a pressed (smaller) radio stays centred and nothing moves.
    // web: mt-px
    let slot = div().mt(sp(1.)).size(px(BOX)).flex_none().flex().items_center().justify_center().child(control);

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
                    .text_color(fg_subtle)
                    .child(web_text(description))
            }))
    });

    let mut row = div()
        .id(ElementId::Name(value))
        .flex()
        .items_start()
        .gap(sp(8.))
        .text_size(px(md.size))
        .line_height(px(md.line_height))
        .text_color(fg)
        .role(Role::RadioButton)
        .aria_toggled(if checked { Toggled::True } else { Toggled::False })
        .when_some(label, |this, label| this.aria_label(label))
        .when_some(description, |this, description| this.aria_description(description))
        .cursor(if disabled { CursorStyle::OperationNotAllowed } else { CursorStyle::PointingHand })
        .when(!disabled, |this| this.group(GROUP))
        .when_some(focus.as_ref(), |this, focus| this.track_focus(&focus.handle))
        .when_some(on_select.filter(|_| !disabled && !checked), |this, select| {
            this.on_click(move |_, window, cx| select(window, cx))
        });
    row.style().refine(&style);
    row.child(slot).children(text)
}

impl RenderOnce for Radio {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::Name(self.value.clone());
        let disabled = self.disabled;
        let focus = (!disabled).then(|| interaction::focus(&key, window, cx));
        let item = ItemCx { checked: self.checked, disabled, focus, key, on_select: self.on_select.take() };
        render_item(self, item, window, cx)
    }
}

/// Exclusive choice among [`Radio`] items (web `RadioGroup`; the web `options` prop is the same items).
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    value: Option<SharedString>,
    items: Vec<Radio>,
    orientation: Orientation,
    disabled: bool,
    aria_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl RadioGroup {
    /// An empty vertical group with nothing selected. `id` keys the items' focus handles: stable and unique.
    pub fn new(id: impl Into<ElementId>) -> Self {
        RadioGroup {
            id: id.into(),
            value: None,
            items: Vec::new(),
            orientation: Orientation::Vertical,
            disabled: false,
            aria_label: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The selected value (controlled); `None` selects nothing.
    pub fn value(mut self, value: Option<impl Into<SharedString>>) -> Self {
        self.value = value.map(Into::into);
        self
    }

    /// Adds one radio.
    pub fn child(mut self, radio: Radio) -> Self {
        self.items.push(radio);
        self
    }

    /// Adds radios (web `options`, or `Radio` children).
    pub fn children(mut self, radios: impl IntoIterator<Item = Radio>) -> Self {
        self.items.extend(radios);
        self
    }

    /// Layout and arrow keys: vertical answers Up/Down, horizontal Left/Right.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Disables every radio.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Accessible name of the group.
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Called with the newly selected value (click, Space/Enter, arrows, Home/End); never with the current value.
    pub fn on_change(mut self, handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let RadioGroup { id, value, items, orientation, disabled, aria_label, on_change, style } = self;
        let enabled: Vec<bool> = items.iter().map(|item| !disabled && !item.disabled).collect();
        let selected = items.iter().position(|item| Some(&item.value) == value.as_ref());
        // Roving tab stop: the selected enabled radio, else the first enabled one.
        let stop = selected.filter(|&i| enabled[i]).or_else(|| enabled.iter().position(|&e| e));
        let keys: Vec<ElementId> =
            items.iter().map(|item| ElementId::NamedChild(Arc::new(id.clone()), item.value.clone())).collect();
        let focus: Vec<Option<interaction::Focus>> = keys
            .iter()
            .enumerate()
            .map(|(i, key)| {
                enabled[i].then(|| {
                    let focus = interaction::focus(key, window, cx);
                    let handle = focus.handle.clone().tab_stop(stop == Some(i));
                    interaction::Focus { handle, visible: focus.visible }
                })
            })
            .collect();

        let values: Vec<SharedString> = items.iter().map(|item| item.value.clone()).collect();
        let handles: Rc<[Option<FocusHandle>]> = focus.iter().map(|f| f.as_ref().map(|f| f.handle.clone())).collect();
        let on_key = on_change.clone().map(|on_change| {
            let (values, handles, selected) = (values.clone(), handles.clone(), selected);
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let forward = match (orientation, event.keystroke.key.as_str()) {
                    (Orientation::Vertical, "down") | (Orientation::Horizontal, "right") => Some(true),
                    (Orientation::Vertical, "up") | (Orientation::Horizontal, "left") => Some(false),
                    _ => None,
                };
                let enabled: Vec<usize> = (0..handles.len()).filter(|&i| handles[i].is_some()).collect();
                if enabled.is_empty() || event.keystroke.modifiers.modified() {
                    return;
                }
                let at = enabled.iter().position(|&i| handles[i].as_ref().is_some_and(|h| h.is_focused(window)));
                let to = match (event.keystroke.key.as_str(), forward) {
                    ("home", _) => enabled[0],
                    ("end", _) => enabled[enabled.len() - 1],
                    (_, Some(forward)) => {
                        let from = at.unwrap_or(0);
                        let n = enabled.len();
                        enabled[if forward { (from + 1) % n } else { (from + n - 1) % n }]
                    }
                    _ => return,
                };
                cx.stop_propagation();
                if let Some(handle) = &handles[to] {
                    window.focus(handle, cx);
                }
                if selected != Some(to) {
                    on_change(&values[to], window, cx);
                }
            }
        });

        let rendered: Vec<_> = items
            .into_iter()
            .zip(keys)
            .zip(focus)
            .enumerate()
            .map(|(i, ((item, key), focus))| {
                let on_select = on_change.clone().map(|on_change| {
                    let value = values[i].clone();
                    Rc::new(move |window: &mut Window, cx: &mut App| on_change(&value, window, cx)) as SelectHandler
                });
                let checked = selected == Some(i);
                let item_cx = ItemCx { checked, disabled: !enabled[i], focus, key, on_select };
                render_item(item, item_cx, window, cx)
            })
            .collect();

        let mut group = div()
            .id(id)
            .flex()
            .items_start()
            .role(Role::RadioGroup)
            .when_some(aria_label, |this, label| this.aria_label(label))
            .map(|this| match orientation {
                Orientation::Vertical => this.flex_col().gap(sp(12.)),
                Orientation::Horizontal => this.flex_row().flex_wrap().gap_x(sp(24.)).gap_y(sp(12.)),
            })
            .when_some(on_key, |this, on_key| this.on_key_down(on_key));
        group.style().refine(&style);
        group.children(rendered)
    }
}
