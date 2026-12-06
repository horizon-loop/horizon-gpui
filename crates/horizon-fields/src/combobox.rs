//! `Combobox`: type-to-filter choice (web `inputs/Combobox.tsx`, GPUIX `inputs/Combobox.tsx`): an input in a well
//! with a tray listbox below it. Focus stays in the input; Up/Down move the highlight (opening the list), Enter
//! chooses, Escape closes, blur resets the text to the chosen label.

use horizon_core::sp;
use crate::keys::{self, Cancel, Down, Up};
use crate::look::EditorSync;
use crate::option_list::{OptionList, RowStyle, SelectOption};
use gpui::{
    App, AppContext, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription,
    Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{Input, InputEvent, InputState};
use horizon_core::ActiveTheme;
use horizon_core::components::{IconName, Text, TextSize, icon_svg};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::field::{FieldSize, Validation, Well};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::interaction::ControlState;
use std::rc::Rc;

/// What a [`Combobox`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum ComboboxEvent {
    /// The user chose an option. Not emitted by [`Combobox::set_value`].
    Change(SharedString),
    OpenChange(bool),
}

type Callback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OpenCallback = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Radix Popover `align="start" sideOffset={6}`.
const PLACEMENT: Placement = Placement { side: Side::Bottom, align: Align::Start, offset: 6., align_offset: 0., margin: 8. };
/// Web `max-h-64`.
const MAX_HEIGHT: f32 = 256.;
/// Chrome's width of a bare `<input size=20>` in 14px Inter (core `TextField`).
const INTRINSIC_WIDTH: f32 = 166.;

/// Type-to-filter choice. An entity, created once:
///
/// ```ignore
/// let combobox = cx.new(|cx| Combobox::new("branch", window, cx).options(branches).placeholder("Checkout branch…"));
/// ```
pub struct Combobox {
    id: ElementId,
    options: Vec<SelectOption>,
    value: Option<SharedString>,
    placeholder: SharedString,
    empty_text: SharedString,
    size: FieldSize,
    disabled: bool,
    validation: Validation,
    state: Option<ControlState>,
    default_open: bool,
    initialized: bool,
    input: Entity<InputState>,
    /// The typed text, shown instead of the chosen label while `dirty`.
    text: SharedString,
    dirty: bool,
    open: Option<OverlayId>,
    list: Entity<OptionList>,
    anchor: Anchor,
    editor: EditorSync,
    on_change: Option<Callback>,
    on_open_change: Option<OpenCallback>,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<ComboboxEvent> for Combobox {}

impl Combobox {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        keys::ensure(cx);
        let id = id.into();
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        let anchor = Anchor::new();
        let this = cx.entity().downgrade();
        let list = cx.new(|_| {
            OptionList::new((id.clone(), "hz-combobox-list"), RowStyle::Combobox, anchor.clone(), move |index, window, cx| {
                let _ = this.update(cx, |combobox, cx| combobox.choose(index, window, cx));
            })
            .max_height(MAX_HEIGHT)
        });
        Combobox {
            id,
            options: Vec::new(),
            value: None,
            placeholder: SharedString::default(),
            empty_text: "No matches".into(),
            size: FieldSize::Md,
            disabled: false,
            validation: Validation::None,
            state: None,
            default_open: false,
            initialized: false,
            input,
            text: SharedString::default(),
            dirty: false,
            open: None,
            list,
            anchor,
            editor: EditorSync::default(),
            on_change: None,
            on_open_change: None,
            _subscriptions: [subscription],
        }
    }

    pub fn options(mut self, options: impl IntoIterator<Item = SelectOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value = (!value.is_empty()).then_some(value);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shown in the tray when nothing matches (default "No matches").
    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = text.into();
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

    /// Opens the list after the first frame, without focus (docs, screenshots).
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> Option<SharedString> {
        self.value.clone()
    }

    /// What the input shows: the typed text while filtering, else the chosen label.
    pub fn text(&self) -> SharedString {
        self.display()
    }

    /// The gpui-base editing state (selection, cursor).
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The highlighted option's value while open.
    pub fn highlighted(&self, cx: &App) -> Option<SharedString> {
        let index = self.list.read(cx).highlight()?;
        self.shown().get(index).map(|o| o.value.clone())
    }

    /// The options matching the typed text, in order.
    pub fn shown(&self) -> Vec<SelectOption> {
        let query = self.query();
        if query.is_empty() {
            return self.options.clone();
        }
        let query = query.to_lowercase();
        self.options.iter().filter(|o| o.label.to_lowercase().contains(&query)).cloned().collect()
    }

    /// Replaces the chosen value (controlled use). Emits nothing.
    pub fn set_value(&mut self, value: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            self.dirty = false;
            self.sync_input(window, cx);
            self.sync_list(cx);
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            if disabled {
                self.close(window, cx);
            }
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

    fn selected(&self) -> Option<&SelectOption> {
        let value = self.value.as_ref()?;
        self.options.iter().find(|o| &o.value == value)
    }

    fn display(&self) -> SharedString {
        if self.dirty { self.text.clone() } else { self.selected().map(|o| o.label.clone()).unwrap_or_default() }
    }

    fn query(&self) -> SharedString {
        if self.dirty { self.text.trim().to_owned().into() } else { SharedString::default() }
    }

    /// Puts the display text in the editor (emits no change event).
    fn sync_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let display = self.display();
        if self.input.read(cx).value() != display {
            self.input.update(cx, |input, cx| input.set_value(display, window, cx));
        }
    }

    fn sync_list(&mut self, cx: &mut Context<Self>) {
        let rows = self.shown();
        let query = self.query();
        let checked = self.value.clone();
        let empty_text = Some(self.empty_text.clone());
        self.list.update(cx, |list, cx| {
            list.set_rows(rows, Vec::new(), cx);
            list.set_query(query, cx);
            list.set_checked(checked, cx);
            list.set_empty_text(empty_text, cx);
        });
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.open.is_some() {
            return;
        }
        self.sync_list(cx);
        let this = cx.entity().downgrade();
        let layer = Overlay::anchored(&self.anchor, self.list.clone())
            .placement(PLACEMENT)
            .take_focus(false)
            .keep_open_on(&self.anchor)
            .on_close(move |_, window, cx| {
                // Deferred: `close` may run inside this entity's update.
                let this = this.clone();
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |combobox, cx| combobox.on_list_closed(window, cx));
                });
            });
        self.open = overlay::open(layer, window, cx);
        cx.notify();
        if let Some(listener) = self.on_open_change.clone() {
            listener(true, window, cx);
        }
        cx.emit(ComboboxEvent::OpenChange(true));
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.open {
            overlay::close(id, window, cx);
        }
    }

    /// The layer closed (any reason): drop the highlight; an outside press also ends filtering.
    fn on_list_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.open else { return };
        if overlay::is_open(id, window, cx) {
            return;
        }
        self.open = None;
        self.list.update(cx, |list, cx| list.set_highlight(None, cx));
        cx.notify();
        if let Some(listener) = self.on_open_change.clone() {
            listener(false, window, cx);
        }
        cx.emit(ComboboxEvent::OpenChange(false));
    }

    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(option) = self.shown().get(index).cloned().filter(|o| !o.disabled) else { return };
        let changed = self.value.as_ref() != Some(&option.value);
        self.value = Some(option.value.clone());
        self.dirty = false;
        self.sync_input(window, cx);
        self.list.update(cx, |list, cx| list.set_highlight(None, cx));
        self.close(window, cx);
        cx.notify();
        if changed {
            if let Some(listener) = self.on_change.clone() {
                listener(&option.value, window, cx);
            }
            cx.emit(ComboboxEvent::Change(option.value));
        }
    }

    fn on_input_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let value = self.input.read(cx).value();
                if value == self.display() {
                    return;
                }
                self.text = value;
                self.dirty = true;
                self.list.update(cx, |list, cx| list.set_highlight(None, cx));
                self.sync_list(cx);
                self.open(window, cx);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                if self.open.is_some()
                    && let Some(index) = self.list.read(cx).highlight()
                {
                    self.choose(index, window, cx);
                }
            }
            InputEvent::Blur => {
                self.dirty = false;
                self.sync_input(window, cx);
                self.list.update(cx, |list, cx| list.set_highlight(None, cx));
                self.close(window, cx);
                cx.notify();
            }
            InputEvent::Focus => cx.notify(),
        }
    }

    fn step(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.shown().is_empty() {
            return;
        }
        self.sync_list(cx);
        self.open(window, cx);
        self.list.update(cx, |list, cx| list.move_highlight(delta, cx));
    }

    fn on_up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, window, cx);
    }

    fn on_down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.step(1, window, cx);
    }

    /// Escape: closes the list and drops the typed text; with nothing open it goes on (a dialog closes).
    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            cx.propagate();
            return;
        }
        self.dirty = false;
        self.sync_input(window, cx);
        self.list.update(cx, |list, cx| list.set_highlight(None, cx));
        self.close(window, cx);
        cx.notify();
    }
}

impl Focusable for Combobox {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for Combobox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let placeholder = self.placeholder.clone();
        self.editor.sync_input(&self.input, &placeholder, window, cx);
        if !self.initialized {
            self.initialized = true;
            let display = self.display();
            self.input.update(cx, |input, cx| input.set_value(display, window, cx));
            if self.default_open {
                let this = cx.entity().downgrade();
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |combobox, cx| combobox.open(window, cx));
                });
            }
        }
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window);
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let fg = theme.color.fg;
        let line_height = theme.text.md.line_height;
        let disabled = self.disabled;
        let focus_input = cx.entity().downgrade();
        let toggle = focus_input.clone();

        let editor = div().flex().flex_grow_1().flex_shrink_1().flex_basis(px(INTRINSIC_WIDTH)).min_w_0().h(px(line_height)).map(|this| {
            if disabled {
                let display = self.display();
                let (text, color) = if display.is_empty() { (self.placeholder.clone(), subtle) } else { (display, fg) };
                this.child(Text::new(text).size(TextSize::Md).color(color).truncate())
            } else {
                this.key_context(keys::COMBOBOX)
                    .on_action(cx.listener(Self::on_up))
                    .on_action(cx.listener(Self::on_down))
                    .on_action(cx.listener(Self::on_cancel))
                    .child(Input::new(&self.input))
            }
        });

        let chevron = div()
            .id("hz-combobox-toggle")
            .debug_selector(|| "hz-combobox-toggle".into())
            .group("hz-combobox-toggle")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(sp(20.))
            .rounded_full()
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // Keep (or move) focus in the input, like the web's preventDefault + focus().
                        window.prevent_default();
                        if let Some(combobox) = focus_input.upgrade() {
                            let handle = combobox.read(cx).focus_handle(cx);
                            handle.focus(window, cx);
                        }
                    })
                    .on_click(move |_: &ClickEvent, window, cx| {
                        let _ = toggle.update(cx, |combobox, cx| {
                            if combobox.open.is_some() { combobox.close(window, cx) } else { combobox.open(window, cx) }
                        });
                    })
            })
            .child(
                icon_svg(IconName::ChevronDown, px(16.))
                    .text_color(subtle)
                    .when(!disabled, |this| this.group_hover("hz-combobox-toggle", move |style| style.text_color(fg))),
            );

        let press = cx.entity().downgrade();
        self.anchor.track(
            Well::new(self.id.clone())
                .size(self.size)
                .focused(focused)
                .state(self.state)
                .validation(self.validation)
                .disabled(disabled)
                .on_press(move |window, cx| {
                    if let Some(combobox) = press.upgrade() {
                        let handle = combobox.read(cx).focus_handle(cx);
                        handle.focus(window, cx);
                    }
                })
                .child(editor)
                .child(chevron),
        )
    }
}
