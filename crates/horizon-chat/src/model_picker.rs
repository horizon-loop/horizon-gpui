//! `ModelPicker` (web `ai/ModelPicker.tsx`, GPUIX `ai/ModelPicker.tsx`): a trigger button that opens a listbox of
//! model tiers with context size and speed/depth meters.
//!
//! Core's overlay pattern (`infra::popover`): the trigger is tracked by an [`Anchor`] in keyed element state, the
//! open layer's id and the uncontrolled value live in keyed state, and the list is a small entity handed to
//! [`overlay::open`], so moving the highlight re-renders the panel alone. The panel is core's popover surface
//! (`bg-hz-overlay rounded-hz-card shadow-hz-3`) at the web's `width={300} className="p-1.5"`, which core's
//! `Popover` (fixed `p-3`) cannot take.
//!
//! Keys while the list has focus (web `ModelList`): Up/Down move the highlight (wrapping), Home/End jump, Enter/Space
//! choose, Tab closes, Escape closes (overlay host). The highlight starts on the chosen model.

use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, ElementId, Entity, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, canvas,
    div, fill, linear_color_stop, linear_gradient, point, prelude::FluentBuilder, px, size,
};
use horizon_core::components::{Badge, BadgeSize, Button, ButtonVariant, Icon, IconName, Text, TextSize};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::list::sunken_highlight;
use horizon_core::infra::menu::{CloseMenu, Confirm, SelectFirst, SelectLast, SelectNext, SelectPrev};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::{ActiveTheme, Size, Surface, Tone};
use std::rc::Rc;

use crate::look::tabular;

/// One model tier (web `ModelOption`). `speed` and `intelligence` are 1..=3 (dots filled of three).
#[derive(Clone, Debug, PartialEq)]
pub struct ModelOption {
    pub id: SharedString,
    pub name: SharedString,
    pub provider: Option<SharedString>,
    pub description: Option<SharedString>,
    /// Context window label, e.g. "200K".
    pub context: Option<SharedString>,
    pub badge: Option<SharedString>,
    pub speed: Option<u8>,
    pub intelligence: Option<u8>,
}

impl ModelOption {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        ModelOption {
            id: id.into(),
            name: name.into(),
            provider: None,
            description: None,
            context: None,
            badge: None,
            speed: None,
            intelligence: None,
        }
    }

    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn context(mut self, context: impl Into<SharedString>) -> Self {
        self.context = Some(context.into());
        self
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// 1..=3.
    pub fn speed(mut self, speed: u8) -> Self {
        self.speed = Some(speed.clamp(1, 3));
        self
    }

    /// 1..=3.
    pub fn intelligence(mut self, intelligence: u8) -> Self {
        self.intelligence = Some(intelligence.clamp(1, 3));
        self
    }
}

const fn tier(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    context: &'static str,
    badge: Option<&'static str>,
    speed: u8,
    intelligence: u8,
) -> ModelOption {
    ModelOption {
        id: SharedString::new_static(id),
        name: SharedString::new_static(name),
        provider: None,
        description: Some(SharedString::new_static(description)),
        context: Some(SharedString::new_static(context)),
        badge: match badge {
            Some(badge) => Some(SharedString::new_static(badge)),
            None => None,
        },
        speed: Some(speed),
        intelligence: Some(intelligence),
    }
}

/// The three Apollo tiers (web `DEFAULT_MODELS`): the default list of the demos and of `PromptComposer` stories.
pub const DEFAULT_MODELS: &[ModelOption] = &[
    tier("apollo-deep", "Apollo Deep", "Hardest refactors and long investigations", "200K", Some("Most capable"), 1, 3),
    tier("apollo-balanced", "Apollo Balanced", "Everyday edits, reviews and tests", "200K", None, 2, 2),
    tier("apollo-fast", "Apollo Fast", "Quick questions and small fixes", "128K", Some("Fastest"), 3, 1),
];

/// Web `DEFAULT_MODEL_ID`.
pub const DEFAULT_MODEL_ID: &str = "apollo-deep";

type ValueChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Web `width={300}`.
const PANEL_WIDTH: f32 = 300.;
/// Web `className="p-1.5"` on the popover.
const PANEL_PAD: f32 = 6.;
/// Web `sideOffset={6}` (styled Popover without an arrow), `collisionPadding={8}`.
const OFFSET: f32 = 6.;
/// Row: `py-2` and `gap-1` between its lines (web `OPTION h-auto flex-col items-stretch gap-1 py-2`).
const ROW_PAD_Y: f32 = 8.;
const ROW_GAP: f32 = 4.;
/// Meter dots: `size-1.5`, `gap-0.5`.
const DOT: f32 = 6.;
const DOT_GAP: f32 = 2.;

#[derive(Default)]
struct PickerState {
    overlay: Option<OverlayId>,
    /// The uncontrolled value (seeded from `default_value` on the first render).
    value: Option<SharedString>,
    initialized: bool,
}

/// Chooses the model tier: a trigger that opens a listbox of tiers. A value component (`RenderOnce`): give it a
/// stable id; its open layer and uncontrolled value live in keyed element state.
///
/// ```ignore
/// ModelPicker::new("model").models(DEFAULT_MODELS).default_value(DEFAULT_MODEL_ID)
///     .on_value_change(|id, _, _| println!("{id}"))
/// ```
#[derive(IntoElement)]
pub struct ModelPicker {
    id: ElementId,
    models: Rc<[ModelOption]>,
    value: Option<SharedString>,
    default_value: Option<SharedString>,
    on_value_change: Option<ValueChange>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
    compact: bool,
    disabled: bool,
}

impl ModelPicker {
    pub fn new(id: impl Into<ElementId>) -> Self {
        ModelPicker {
            id: id.into(),
            models: Rc::from([]),
            value: None,
            default_value: None,
            on_value_change: None,
            open: None,
            default_open: false,
            on_open_change: None,
            compact: false,
            disabled: false,
        }
    }

    /// The tiers offered. Pass an `Rc<[ModelOption]>` the owner keeps to avoid copying the list each frame.
    pub fn models(mut self, models: impl Into<Rc<[ModelOption]>>) -> Self {
        self.models = models.into();
        self
    }

    /// Controlled value (a model id); pair with [`ModelPicker::on_value_change`].
    pub fn value(mut self, id: impl Into<SharedString>) -> Self {
        self.value = Some(id.into());
        self
    }

    pub fn default_value(mut self, id: impl Into<SharedString>) -> Self {
        self.default_value = Some(id.into());
        self
    }

    /// The user chose another model.
    pub fn on_value_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(listener));
        self
    }

    /// Controlled open state; pair with [`ModelPicker::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Runs after the list opened (`true`) or closed (`false`) for any reason.
    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }

    /// Ghost `sm` trigger for toolbars, opening upward. Default: a keycap `md` trigger opening downward.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Opens, closes and chooses for one picker; cloned into the trigger's click handler and the deferred controlled
/// open.
#[derive(Clone)]
struct PickerHandle {
    state: Entity<PickerState>,
    anchor: Anchor,
    models: Rc<[ModelOption]>,
    current: SharedString,
    side: Side,
    /// The owner controls the value: choosing only reports it.
    controlled: bool,
    on_value_change: Option<ValueChange>,
    on_open_change: Option<OpenChange>,
}

impl PickerHandle {
    fn is_open(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).overlay.is_some_and(|id| overlay::is_open(id, window, cx))
    }

    fn set_open(&self, open: bool, window: &mut Window, cx: &mut App) {
        match (open, self.state.read(cx).overlay) {
            (false, Some(id)) => overlay::close(id, window, cx),
            (true, _) if !self.is_open(window, cx) => self.open(window, cx),
            _ => {}
        }
    }

    fn open(&self, window: &mut Window, cx: &mut App) {
        let focus = cx.focus_handle();
        let active = self.models.iter().position(|m| m.id == self.current).unwrap_or(0);
        let chooser = self.clone();
        let closer = self.clone();
        let list = cx.new(|_| ModelList {
            models: self.models.clone(),
            current: self.current.clone(),
            active,
            focus: focus.clone(),
            on_choose: Rc::new(move |id, window, cx| chooser.choose(id, window, cx)),
            on_dismiss: Rc::new(move |window, cx| closer.set_open(false, window, cx)),
        });
        let state = self.state.downgrade();
        let on_open_change = self.on_open_change.clone();
        let layer = Overlay::anchored(&self.anchor, list)
            .placement(Placement { side: self.side, align: Align::Start, offset: OFFSET, align_offset: 0., margin: 8. })
            .focus(&focus)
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
        let id = overlay::open(layer, window, cx);
        self.state.update(cx, |state, cx| {
            state.overlay = id;
            cx.notify();
        });
        if let Some(listener) = &self.on_open_change {
            listener(true, window, cx);
        }
    }

    /// Web `onChoose`: set the value (reported when it changed), then close.
    fn choose(&self, id: &SharedString, window: &mut Window, cx: &mut App) {
        if *id != self.current {
            if !self.controlled {
                self.state.update(cx, |state, cx| {
                    state.value = Some(id.clone());
                    cx.notify();
                });
            }
            if let Some(listener) = &self.on_value_change {
                listener(id, window, cx);
            }
        }
        self.set_open(false, window, cx);
    }
}

impl RenderOnce for ModelPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let anchor = Anchor::keyed((self.id.clone(), "hz-model-anchor"), window, cx);
        let state = window.use_keyed_state((self.id.clone(), "hz-model-picker"), cx, |_, _| PickerState::default());
        let first = !state.read(cx).initialized;
        if first {
            let seed = self.default_value.clone();
            state.update(cx, |state, _| {
                state.initialized = true;
                state.value = seed;
            });
        }
        let controlled = self.value.is_some();
        let current = self.value.clone().or_else(|| state.read(cx).value.clone()).unwrap_or_default();
        let selected = self.models.iter().find(|m| m.id == current).or(self.models.first());
        let label = selected.map_or_else(|| SharedString::new_static("Model"), |m| m.name.clone());
        let handle = PickerHandle {
            state: state.clone(),
            anchor: anchor.clone(),
            models: self.models.clone(),
            current: selected.map(|m| m.id.clone()).unwrap_or_default(),
            side: if self.compact { Side::Top } else { Side::Bottom },
            controlled,
            on_value_change: self.on_value_change,
            on_open_change: self.on_open_change,
        };

        // Controlled and default-open state is applied after this frame (the trigger has bounds once it painted, and
        // the overlay host must not be updated while the window root renders). Disabled never opens.
        let wanted = self.open.or((first && self.default_open).then_some(true)).map(|open| open && !self.disabled);
        let is_open = state.read(cx).overlay.is_some();
        if let Some(open) = wanted.filter(|&open| open != is_open) {
            let handle = handle.clone();
            window.defer(cx, move |window, cx| handle.set_open(open, window, cx));
        }

        let (variant, size) = if self.compact { (ButtonVariant::Ghost, Size::Sm) } else { (ButtonVariant::Secondary, Size::Md) };
        let trigger = Button::new("hz-model-trigger", label)
            .variant(variant)
            .size(size)
            .disabled(self.disabled)
            .trailing(IconName::ChevronDown)
            .on_click(move |_: &ClickEvent, window, cx| {
                let open = handle.is_open(window, cx);
                handle.set_open(!open, window, cx);
            });
        // Web `self-start` on the trigger.
        anchor.track(div().id(self.id).flex().flex_none().self_start().child(trigger))
    }
}

type Choose = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Dismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// The open listbox (web `ModelList`): its own entity in the overlay layer, so the highlight re-renders it alone.
struct ModelList {
    models: Rc<[ModelOption]>,
    current: SharedString,
    active: usize,
    focus: FocusHandle,
    on_choose: Choose,
    on_dismiss: Dismiss,
}

impl ModelList {
    fn set_active(&mut self, index: usize, cx: &mut Context<Self>) {
        if index != self.active && index < self.models.len() {
            self.active = index;
            cx.notify();
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.models.len() as isize;
        if n > 0 {
            self.set_active((self.active as isize + delta).rem_euclid(n) as usize, cx);
        }
    }

    fn choose_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(model) = self.models.get(self.active) {
            let (choose, id) = (self.on_choose.clone(), model.id.clone());
            cx.defer_in(window, move |_, window, cx| choose(&id, window, cx));
        }
    }

    fn on_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.step(1, cx);
    }

    fn on_prev(&mut self, _: &SelectPrev, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, cx);
    }

    fn on_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.set_active(0, cx);
    }

    fn on_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.set_active(self.models.len().saturating_sub(1), cx);
    }

    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.choose_active(window, cx);
    }

    fn on_close(&mut self, _: &CloseMenu, window: &mut Window, cx: &mut Context<Self>) {
        let dismiss = self.on_dismiss.clone();
        cx.defer_in(window, move |_, window, cx| dismiss(window, cx));
    }
}

/// Web `Meter`: the label and three 6px dots, `n` filled in `fg-muted`, the rest `bg-hz-groove` (a hard 50% split,
/// dark half beside the highlight half). The dots paint in one canvas.
fn meter(label: &'static str, n: u8, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (on, [groove_dark, groove_light]) = (theme.color.fg_muted, theme.depth.groove);
    let dots = canvas(
        |_, _, _| {},
        move |bounds: Bounds<gpui::Pixels>, _, window, _| {
            for i in 0..3u8 {
                let origin = point(bounds.origin.x + px(i as f32 * (DOT + DOT_GAP)), bounds.origin.y);
                let dot = Bounds::new(origin, size(px(DOT), px(DOT)));
                let paint = if i < n {
                    on.into()
                } else {
                    linear_gradient(90., linear_color_stop(groove_dark, 0.5), linear_color_stop(groove_light, 0.5))
                };
                window.paint_quad(fill(dot, paint).corner_radii(px(DOT / 2.)));
            }
        },
    )
    .flex_none()
    .w(px(3. * DOT + 2. * DOT_GAP))
    .h(px(DOT));
    div().flex().flex_none().items_center().gap(px(4.)).child(label).child(dots)
}

impl Render for ModelList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fg, muted, subtle) = (theme.color.fg, theme.color.fg_muted, theme.color.fg_subtle);
        let (md, sm, xs) = (theme.text.md, theme.text.sm, theme.text.xs);
        let (radius, key_radius) = (theme.radius.card, theme.radius.key);
        let depth = theme.depth.elevation[3].clone();

        let rows = self.models.iter().enumerate().map(|(index, model)| {
            let chosen = model.id == self.current;
            let has_meta = model.context.is_some() || model.speed.is_some() || model.intelligence.is_some();
            let height = 2. * ROW_PAD_Y
                + md.line_height
                + model.description.as_ref().map_or(0., |_| ROW_GAP + sm.line_height)
                + if has_meta { ROW_GAP + xs.line_height } else { 0. };
            let id = model.id.clone();
            let choose = self.on_choose.clone();
            let title = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(md.line_height))
                .child(div().min_w_0().child(Text::new(model.name.clone()).size(TextSize::Md).weight(FontWeight::MEDIUM).truncate()))
                .children(model.badge.clone().map(|badge| Badge::new(badge).tone(Tone::Neutral).size(BadgeSize::Sm)))
                .when(chosen, |this| this.child(div().ml_auto().flex_none().child(Icon::new(IconName::Check).size(px(14.)).color(fg))));
            let meta = has_meta.then(|| {
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(12.))
                    .gap_y(px(4.))
                    .text_size(px(xs.size))
                    .line_height(px(xs.line_height))
                    .text_color(subtle)
                    .children(model.context.as_ref().map(|context| div().font_features(tabular()).child(format!("{context} context"))))
                    .children(model.speed.map(|n| meter("Speed", n, cx)))
                    .children(model.intelligence.map(|n| meter("Depth", n, cx)))
            });
            div()
                .id(ElementId::Name(model.id.clone()))
                .relative()
                .flex()
                .flex_col()
                .gap(px(ROW_GAP))
                .py(px(ROW_PAD_Y))
                .px(px(10.))
                .rounded(px(key_radius))
                .when(index == self.active, |this| this.child(div().absolute().inset_0().child(sunken_highlight(height, cx))))
                .on_hover(cx.listener(move |list, hovered: &bool, _, cx| {
                    if *hovered {
                        list.set_active(index, cx);
                    }
                }))
                .on_click(move |_, window, cx| choose(&id, window, cx))
                .child(title)
                .children(model.description.clone().map(|d| Text::new(d).size(TextSize::Sm).color(muted)))
                .children(meta)
        });

        Surface::on(
            div()
                .id("hz-model-list")
                .track_focus(&self.focus)
                // Core's list keys (`infra::menu`): Up/Down, Home/End, Enter/Space, Tab.
                .key_context("HzMenu")
                .on_action(cx.listener(Self::on_next))
                .on_action(cx.listener(Self::on_prev))
                .on_action(cx.listener(Self::on_first))
                .on_action(cx.listener(Self::on_last))
                .on_action(cx.listener(Self::on_confirm))
                .on_action(cx.listener(Self::on_close)),
            depth,
            radius,
        )
        .flex()
        .flex_col()
        .gap(px(2.))
        .w(px(PANEL_WIDTH))
        .p(px(PANEL_PAD))
        .text_color(fg)
        .text_size(px(md.size))
        .line_height(px(md.line_height))
        .children(rows)
    }
}
