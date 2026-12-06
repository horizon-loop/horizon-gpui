//! `TextArea`: multi-line text input in a sunken well (web `inputs/TextArea.tsx`, GPUIX `inputs/TextArea.tsx`).
//! Grows with its content from `min_rows` to `max_rows` (then scrolls), like the web's auto-grow.
//!
//! The well's height follows the editor: gpui-base's auto-grow textarea sizes itself to its wrapped rows; it sits in
//! an absolutely positioned content box (so the well's height does not constrain it), whose measured height becomes
//! the well's height on the next frame ([`crate::grow::Grow`]). The first frame estimates the rows from the newlines.

use horizon_core::sp;
use crate::grow::Grow;
use crate::look::EditorSync;
use gpui::{
    App, AppContext, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, ParentElement,
    Render, SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{InputEvent, Textarea, TextareaState};
use horizon_core::ActiveTheme;
use horizon_core::components::{Text, TextSize};
use horizon_core::infra::field::{Validation, Well};
use horizon_core::interaction::ControlState;
use std::rc::Rc;

/// What a [`TextArea`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum TextAreaEvent {
    /// The user edited the text. Not emitted by [`TextArea::set_value`].
    Change(SharedString),
}

type Callback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Web `py-2` inside the well.
const PAD_Y: f32 = 8.;
/// Web `px-3` (the well's padding; the content box is absolute, so it repeats it).
const PAD_X: f32 = 12.;

/// Multi-line text input. An entity, created once:
///
/// ```ignore
/// let area = cx.new(|cx| TextArea::new("commit", window, cx).placeholder("Describe the change…"));
/// ```
pub struct TextArea {
    id: ElementId,
    input: Entity<TextareaState>,
    value: SharedString,
    pending_value: Option<SharedString>,
    placeholder: SharedString,
    min_rows: usize,
    max_rows: usize,
    auto_grow: bool,
    validation: Validation,
    state: Option<ControlState>,
    disabled: bool,
    mono: bool,
    bare: bool,
    grow: Grow,
    applied_rows: Option<(bool, usize, usize)>,
    editor: EditorSync,
    on_change: Option<Callback>,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<TextAreaEvent> for TextArea {}

impl TextArea {
    /// Auto-grow from 3 to 12 rows (web defaults).
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        TextArea {
            id: id.into(),
            input,
            value: SharedString::default(),
            pending_value: None,
            placeholder: SharedString::default(),
            min_rows: 3,
            max_rows: 12,
            auto_grow: true,
            validation: Validation::None,
            state: None,
            disabled: false,
            mono: false,
            bare: false,
            grow: Grow::default(),
            applied_rows: None,
            editor: EditorSync::default(),
            on_change: None,
            _subscriptions: [subscription],
        }
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value = value.clone();
        self.pending_value = Some(value);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Rows shown while (nearly) empty; default 3.
    pub fn min_rows(mut self, rows: usize) -> Self {
        self.min_rows = rows.max(1);
        self
    }

    /// Rows before it scrolls; default 12.
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.max_rows = rows.max(1);
        self
    }

    /// Default true. Off: a fixed `min_rows` box that scrolls.
    pub fn auto_grow(mut self, auto_grow: bool) -> Self {
        self.auto_grow = auto_grow;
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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn mono(mut self, mono: bool) -> Self {
        self.mono = mono;
        self
    }

    /// No well: the bare editor for hosts that draw their own surface (a prompt composer).
    pub fn bare(mut self, bare: bool) -> Self {
        self.bare = bare;
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> SharedString {
        self.value.clone()
    }

    /// Replaces the text (controlled use). Emits nothing.
    pub fn set_value(&mut self, value: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let value = value.into();
        self.pending_value = None;
        self.value = value.clone();
        self.input.update(cx, |input, cx| input.set_value(value, window, cx));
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

    /// The gpui-base editing state (selection, cursor).
    pub fn input(&self) -> &Entity<TextareaState> {
        &self.input
    }

    fn on_input_event(&mut self, _: &Entity<TextareaState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let value = self.input.read(cx).value();
                if value == self.value {
                    return;
                }
                self.value = value.clone();
                if let Some(listener) = self.on_change.clone() {
                    listener(&value, window, cx);
                }
                cx.emit(TextAreaEvent::Change(value));
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => {}
        }
    }

    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(value) = self.pending_value.take() {
            self.input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let rows = (self.auto_grow, self.min_rows, self.max_rows.max(self.min_rows));
        if self.applied_rows != Some(rows) {
            self.applied_rows = Some(rows);
            let (auto_grow, min, max) = rows;
            self.input.update(cx, |input, cx| {
                if auto_grow { input.set_auto_grow(min, max, cx) } else { input.set_rows(min, cx) }
            });
        }
        let placeholder = self.placeholder.clone();
        self.editor.sync_textarea(&self.input, &placeholder, window, cx);
    }
}

impl Focusable for TextArea {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor(window, cx);
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        let theme = cx.theme();
        let line = theme.text.md.line_height;
        let fg = theme.color.fg;
        let subtle = theme.color.fg_subtle;
        let mono = self.mono.then(|| theme.font.mono.clone());
        let max_rows = self.max_rows.max(self.min_rows);

        let editor = div().w_full().when_some(mono, |this, family| this.font_family(family)).map(|this| {
            if self.disabled {
                let (text, color) = if self.value.is_empty() { (self.placeholder.clone(), subtle) } else { (self.value.clone(), fg) };
                let rows = if self.auto_grow { max_rows } else { self.min_rows };
                this.min_h(px(self.min_rows as f32 * line))
                    .max_h(px(rows as f32 * line))
                    .overflow_hidden()
                    .child(Text::new(text).size(TextSize::Md).color(color))
            } else {
                this.child(Textarea::new(&self.input))
            }
        });

        if self.bare {
            return div().flex().w_full().text_color(fg).child(editor).into_any_element();
        }

        // First frame: the newline count, clamped like the editor clamps its rows.
        let rows = if self.auto_grow { (self.value.lines().count().max(1)).clamp(self.min_rows, max_rows) } else { self.min_rows };
        let estimate = 2. * PAD_Y + rows as f32 * line;
        let content = div().px(sp(PAD_X)).py(sp(PAD_Y)).child(editor);
        let press = cx.entity().downgrade();
        Well::new(self.id.clone())
            .height(Some(self.grow.height(estimate)))
            .focused(focused)
            .state(self.state)
            .validation(self.validation)
            .disabled(self.disabled)
            .on_press(move |window, cx| {
                if let Some(area) = press.upgrade() {
                    let handle = area.read(cx).focus_handle(cx);
                    handle.focus(window, cx);
                }
            })
            .child(self.grow.content(content, cx.entity().downgrade()))
            .into_any_element()
    }
}
