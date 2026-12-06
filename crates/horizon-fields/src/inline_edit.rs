//! `InlineEdit`: text that turns into an input on click or Enter (web `inputs/InlineEdit.tsx`, GPUIX
//! `inputs/InlineEdit.tsx`). Enter or blur commits, Escape cancels.

use horizon_core::sp;
use crate::keys::{self, Cancel};
use crate::look::{DISABLED_OPACITY, EditorSync, field_focus_layers, validation_ring};
use gpui::{
    App, AppContext, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{Input, InputEvent, InputState};
use horizon_core::components::{Text, TextSize};
use horizon_core::infra::field::Validation;
use horizon_core::interaction::{ControlState, focus_ring};
use horizon_core::ActiveTheme;
use std::rc::Rc;

/// What an [`InlineEdit`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum InlineEditEvent {
    /// A committed edit that changed the value (Enter or blur). Not emitted by [`InlineEdit::set_value`].
    Change(SharedString),
}

type Callback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Text that turns into an input on click or Enter. An entity (it keeps the editing state and the draft):
///
/// ```ignore
/// let edit = cx.new(|cx| InlineEdit::new("branch", window, cx).default_value("feature/rate-table")
///     .on_change(|value, _, _| println!("{value}")));
/// // render: .child(edit.clone())
/// ```
///
/// Uncontrolled by default; controlled owners call [`InlineEdit::set_value`] (no event comes back) and update their
/// model from `on_change`, which runs once per committed change.
pub struct InlineEdit {
    id: ElementId,
    value: SharedString,
    placeholder: SharedString,
    disabled: bool,
    validation: Validation,
    state: Option<ControlState>,
    size: TextSize,
    mono: bool,
    editing: bool,
    /// Set once a session ended, so the blur after Enter / Escape does not commit a second time.
    done: bool,
    button: FocusHandle,
    input: Entity<InputState>,
    on_change: Option<Callback>,
    editor: EditorSync,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<InlineEditEvent> for InlineEdit {}

impl InlineEdit {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        keys::ensure(cx);
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        InlineEdit {
            id: id.into(),
            value: SharedString::default(),
            placeholder: "Untitled".into(),
            disabled: false,
            validation: Validation::None,
            state: None,
            size: TextSize::Md,
            mono: false,
            editing: false,
            done: true,
            button: cx.focus_handle().tab_stop(true),
            input,
            on_change: None,
            editor: EditorSync::default(),
            _subscriptions: [subscription],
        }
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    /// Shown in `fg-subtle` while empty (default "Untitled").
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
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

    /// Static hover, pressed or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Text size of the label and the editor (default `md`; port addition, the web passes it as a class).
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = size;
        self
    }

    /// Mono label and editor (port addition).
    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// Each committed change (Enter or blur with a different draft).
    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> SharedString {
        self.value.clone()
    }

    /// The text while editing (the draft), else the value.
    pub fn draft(&self, cx: &App) -> SharedString {
        if self.editing { self.input.read(cx).value() } else { self.value.clone() }
    }

    pub fn is_editing(&self) -> bool {
        self.editing
    }

    /// Replaces the value (controlled use). Emits nothing; an open editor keeps its draft.
    pub fn set_value(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>) {
        let value = value.into();
        if value != self.value {
            self.value = value;
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            if disabled && self.editing {
                self.finish(false, false, window, cx);
            }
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

    /// Opens the editor with the value as draft and focuses it (what a click or Enter on the text does).
    pub fn start_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.editing {
            return;
        }
        self.done = false;
        self.editing = true;
        let value = self.value.clone();
        self.input.update(cx, |input, cx| {
            input.set_value(value, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// Closes the editor: `commit` keeps the draft when it changed; `restore_focus` moves focus back to the text.
    fn finish(&mut self, commit: bool, restore_focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        self.done = true;
        self.editing = false;
        if restore_focus {
            self.button.focus(window, cx);
        }
        cx.notify();
        let draft = self.input.read(cx).value();
        if commit && draft != self.value {
            self.value = draft.clone();
            if let Some(listener) = self.on_change.clone() {
                listener(&draft, window, cx);
            }
            cx.emit(InlineEditEvent::Change(draft));
        }
    }

    fn on_input_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        match event {
            // The editor grows with the draft.
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => self.finish(true, true, window, cx),
            InputEvent::Blur => self.finish(true, false, window, cx),
            InputEvent::Focus => {}
        }
    }

    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = self.placeholder.clone();
        self.editor.sync_input(&self.input, &placeholder, window, cx);
    }
}

impl Focusable for InlineEdit {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.editing { self.input.read(cx).focus_handle(cx) } else { self.button.clone() }
    }
}

impl Render for InlineEdit {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor(window, cx);
        let editing = self.editing && !self.disabled;
        let focus_visible = !editing && self.button.is_focused(window) && window.last_input_was_keyboard();
        let mono_family = self.mono.then(|| cx.theme().font.mono.clone());
        let draft_len = if editing { self.input.read(cx).value().chars().count() } else { 0 };
        // CSS `ch`: the advance of "0" in the editor's font.
        let ch = if editing {
            let mut style = window.text_style();
            if let Some(family) = &mono_family {
                style.font_family = family.clone();
            }
            let size = self.size.step(&cx.theme().text).size;
            let run = style.to_run(1);
            window.text_system().shape_line("0".into(), px(size), &[run], None).width.as_f32()
        } else {
            0.
        };

        let theme = cx.theme();
        let c = &theme.color;
        let step = self.size.step(&theme.text);
        let radius = theme.radius.chip;
        let height = theme.space.control_sm;
        let validation = match self.validation {
            Validation::None => None,
            Validation::Error => Some(c.danger),
            Validation::Warning => Some(c.warning),
            Validation::Success => Some(c.success),
        };

        if editing {
            let width = (draft_len.max(6) + 2) as f32 * ch;
            return div()
                .id(self.id.clone())
                .key_context(keys::INLINE_EDIT)
                .on_action(cx.listener(|this, _: &Cancel, window, cx| this.finish(false, true, window, cx)))
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .flex_none()
                .h(px(height))
                .w(px(width))
                .px(sp(6.))
                .rounded(px(radius))
                .bg(c.surface)
                .text_color(c.fg)
                .text_size(px(step.size))
                .line_height(px(step.line_height))
                .when_some(mono_family, |this, family| this.font_family(family))
                .cursor_text()
                .children(field_focus_layers(radius, c.focus_ring))
                .when_some(validation, |this, color| this.child(validation_ring(radius, color)))
                .child(div().flex_1().min_w_0().h(px(step.line_height)).child(Input::new(&self.input)))
                .into_any_element();
        }

        let fill = match self.state {
            Some(ControlState::Hover) => Some(c.hover),
            Some(ControlState::Pressed) => Some(c.pressed),
            _ => None,
        };
        let ring = (focus_visible || self.state == Some(ControlState::Focused)) && !self.disabled;
        let hover = c.hover;
        let empty = self.value.is_empty();
        let text = if empty { self.placeholder.clone() } else { self.value.clone() };
        let color = if empty { c.fg_subtle } else { c.fg };
        let focus_color = c.focus_ring;
        let live = !self.disabled && self.state.is_none();
        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .flex_none()
            .max_w_full()
            .min_w_0()
            .h(px(height))
            .px(sp(6.))
            .rounded(px(radius))
            .when_some(fill, |this, fill| this.bg(fill))
            .when(!self.disabled, |this| {
                this.track_focus(&self.button).cursor_text().on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.start_editing(window, cx)
                }))
            })
            .when(live, |this| this.hover(move |style| style.bg(hover)))
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY).cursor_not_allowed())
            .when_some(mono_family, |this, family| this.font_family(family))
            .child(Text::new(text).size(self.size).color(color).truncate())
            .when(ring, |this| this.child(focus_ring(radius, focus_color)))
            .into_any_element()
    }
}
