//! `NumberField`: numeric input with stacked stepper chevrons (web `inputs/NumberField.tsx`, GPUIX
//! `inputs/NumberField.tsx`). Up/Down step, values clamp to min/max; typing edits a draft that commits on Enter or
//! blur (an empty or unparsable draft reverts).

use horizon_core::sp;
use crate::keys::{self, Down, Up};
use crate::look::{DISABLED_OPACITY, EditorSync};
use gpui::{
    App, AppContext, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, FontFeatures,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{Input, InputEvent, InputState};
use horizon_core::ActiveTheme;
use horizon_core::components::{IconName, Text, TextSize, icon_svg};
use horizon_core::infra::field::{FieldSize, Validation, Well};
use horizon_core::interaction::ControlState;
use std::rc::Rc;
use std::sync::Arc;

/// What a [`NumberField`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum NumberFieldEvent {
    /// A committed new value (step, Enter, blur). Not emitted by [`NumberField::set_value`].
    Change(f64),
}

type Callback = Rc<dyn Fn(f64, &mut Window, &mut App)>;

/// Core `TextField`'s editor flex basis.
const INTRINSIC_WIDTH: f32 = 166.;

/// Decimal places of `n` as JavaScript prints it (`String(n).split(".")[1].length`).
fn decimals(n: f64) -> usize {
    let text = format!("{n}");
    text.split_once('.').map_or(0, |(_, fraction)| fraction.len())
}

/// JavaScript `String(n)` for the values a field shows (no exponent forms in practice).
fn format_number(n: f64) -> SharedString {
    format!("{n}").into()
}

/// Numeric input with steppers. An entity, created once:
///
/// ```ignore
/// let field = cx.new(|cx| NumberField::new("font-size", window, cx).default_value(12.).unit("px"));
/// ```
pub struct NumberField {
    id: ElementId,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    unit: Option<SharedString>,
    placeholder: SharedString,
    size: FieldSize,
    disabled: bool,
    validation: Validation,
    state: Option<ControlState>,
    input: Entity<InputState>,
    /// The typed text, until it commits.
    draft: Option<SharedString>,
    initialized: bool,
    editor: EditorSync,
    on_change: Option<Callback>,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<NumberFieldEvent> for NumberField {}

impl NumberField {
    /// Range 0..=100, step 1, value 0 (web defaults: `defaultValue = min`).
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        keys::ensure(cx);
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        NumberField {
            id: id.into(),
            value: 0.,
            min: 0.,
            max: 100.,
            step: 1.,
            unit: None,
            placeholder: SharedString::default(),
            size: FieldSize::Md,
            disabled: false,
            validation: Validation::None,
            state: None,
            input,
            draft: None,
            initialized: false,
            editor: EditorSync::default(),
            on_change: None,
            _subscriptions: [subscription],
        }
    }

    pub fn default_value(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    pub fn min(mut self, min: f64) -> Self {
        self.min = min;
        self
    }

    pub fn max(mut self, max: f64) -> Self {
        self.max = max;
        self
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    /// Suffix after the number (`px`), `text-sm fg-subtle`.
    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn validation(mut self, validation: Validation) -> Self {
        self.validation = validation;
        self
    }

    /// Static hover or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn on_change(mut self, listener: impl Fn(f64, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    /// The gpui-base editing state (selection, cursor).
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    /// What the editor shows: the draft while typing, else the value.
    pub fn text(&self) -> SharedString {
        self.draft.clone().unwrap_or_else(|| format_number(self.value))
    }

    /// Replaces the value (controlled use; clamped). Emits nothing.
    pub fn set_value(&mut self, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = None;
        self.value = self.clamp(value);
        self.show_value(window, cx);
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            cx.notify();
        }
    }

    pub fn set_validation(&mut self, validation: Validation, cx: &mut Context<Self>) {
        if self.validation != validation {
            self.validation = validation;
            cx.notify();
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if !self.disabled {
            self.input.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    /// Steps the value by `direction` × step (what the arrow keys and the chevrons do).
    pub fn nudge(&mut self, direction: f64, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let base = self.parsed_draft().map_or(self.value, |n| self.clamp(n));
        self.commit(base + direction * self.step, window, cx);
    }

    fn precision(&self) -> i32 {
        decimals(self.step).max(decimals(self.min)) as i32
    }

    /// `Math.min(max, Math.max(min, Number(n.toFixed(precision))))`.
    fn clamp(&self, n: f64) -> f64 {
        let scale = 10f64.powi(self.precision());
        ((n * scale).round() / scale).clamp(self.min, self.max)
    }

    fn parsed_draft(&self) -> Option<f64> {
        let draft = self.draft.as_ref()?;
        let trimmed = draft.trim();
        if trimmed.is_empty() { None } else { trimmed.parse::<f64>().ok().filter(|n| n.is_finite()) }
    }

    fn show_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = format_number(self.value);
        if self.input.read(cx).value() != text {
            self.input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    fn commit(&mut self, n: f64, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = None;
        let next = self.clamp(n);
        let changed = next != self.value;
        self.value = next;
        self.show_value(window, cx);
        cx.notify();
        if changed {
            if let Some(listener) = self.on_change.clone() {
                listener(next, window, cx);
            }
            cx.emit(NumberFieldEvent::Change(next));
        }
    }

    /// Enter / blur: a number commits (clamped), anything else reverts to the value.
    fn commit_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft.is_none() {
            return;
        }
        match self.parsed_draft() {
            Some(n) => self.commit(n, window, cx),
            None => {
                self.draft = None;
                self.show_value(window, cx);
                cx.notify();
            }
        }
    }

    fn on_input_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let text = self.input.read(cx).value();
                if text != self.text() {
                    self.draft = Some(text);
                }
            }
            InputEvent::PressEnter { .. } => self.commit_draft(window, cx),
            InputEvent::Blur => {
                self.commit_draft(window, cx);
                cx.notify();
            }
            InputEvent::Focus => cx.notify(),
        }
    }

    fn on_up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.nudge(1., window, cx);
    }

    fn on_down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.nudge(-1., window, cx);
    }

    fn stepper(&self, up: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let fg = theme.color.fg;
        let hover = theme.color.hover;
        let radius = theme.radius.chip;
        let at_limit = if up { self.value >= self.max } else { self.value <= self.min };
        let live = !self.disabled && !at_limit;
        let group: SharedString = if up { "hz-number-up".into() } else { "hz-number-down".into() };
        div()
            .id(if up { "hz-number-up" } else { "hz-number-down" })
            .debug_selector(move || if up { "hz-number-up".into() } else { "hz-number-down".into() })
            .group(group.clone())
            .flex()
            .items_center()
            .justify_center()
            .h(sp(14.))
            .w(sp(20.))
            .rounded(px(radius))
            .when(at_limit && !self.disabled, |this| this.opacity(DISABLED_OPACITY))
            .when(live, |this| {
                this.hover(move |style| style.bg(hover))
                    // Not a tab stop and never takes focus from the editor (web `tabIndex={-1}`).
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(move |field, _: &ClickEvent, window, cx| field.nudge(if up { 1. } else { -1. }, window, cx)))
            })
            .child(
                icon_svg(if up { IconName::ChevronUp } else { IconName::ChevronDown }, px(12.))
                    .text_color(subtle)
                    .when(live, |this| this.group_hover(group, move |style| style.text_color(fg))),
            )
    }
}

impl Focusable for NumberField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for NumberField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let placeholder = self.placeholder.clone();
        self.editor.sync_input(&self.input, &placeholder, window, cx);
        if !self.initialized {
            self.initialized = true;
            // Like the web, the default value shows as given (clamping happens on the first step or commit).
            self.show_value(window, cx);
        }
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        let up = self.stepper(true, cx).into_any_element();
        let down = self.stepper(false, cx).into_any_element();
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let fg = theme.color.fg;
        let line_height = theme.text.md.line_height;
        let disabled = self.disabled;
        let tabular = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let text = self.text();

        let editor = div()
            .flex()
            .flex_grow_1()
            .flex_shrink_1()
            .flex_basis(px(INTRINSIC_WIDTH))
            .min_w_0()
            .h(px(line_height))
            .font_features(tabular)
            .map(|this| {
                if disabled {
                    this.child(Text::new(text).size(TextSize::Md).color(fg).truncate())
                } else {
                    this.key_context(keys::NUMBER_FIELD)
                        .on_action(cx.listener(Self::on_up))
                        .on_action(cx.listener(Self::on_down))
                        .child(Input::new(&self.input))
                }
            });

        let press = cx.entity().downgrade();
        Well::new(self.id.clone())
            .size(self.size)
            .focused(focused)
            .state(self.state)
            .validation(self.validation)
            .disabled(disabled)
            .on_press(move |window, cx| {
                if let Some(field) = press.upgrade() {
                    let handle = field.read(cx).focus_handle(cx);
                    handle.focus(window, cx);
                }
            })
            .child(editor)
            .when_some(self.unit.clone(), |this, unit| {
                this.child(div().flex_none().child(Text::new(unit).size(TextSize::Sm).color(subtle)))
            })
            // Web `pr-1.5` on the well: the steppers sit 6px from the edge, not the well's 12.
            // web: pr-1.5 (NumberField) — negative margin trims the well's 12px right padding to 6
            .child(div().flex().flex_col().flex_none().mr(sp(-6.)).child(up).child(down))
    }
}
