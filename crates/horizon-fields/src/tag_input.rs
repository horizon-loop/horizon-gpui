//! `TagInput`: free-form tags (web `inputs/TagInput.tsx`, GPUIX `inputs/TagInput.tsx`): removable chips plus an
//! inline input. Enter or comma adds, Backspace on an empty input removes the last tag; suggestions open in a tray
//! below (Up/Down, Enter, Escape) while the input has focus.

use horizon_core::sp;
use crate::grow::Grow;
use crate::keys::{self, Cancel, Down, RemoveLast, Up};
use crate::look::EditorSync;
use crate::option_list::{OptionList, RowStyle, SelectOption};
use gpui::{
    Animation, AnimationExt, App, AppContext, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_base::input::{Input, InputEvent, InputState};
use horizon_core::components::{Tag, Text, TextSize};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::field::{Validation, Well};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::interaction::ControlState;
use horizon_core::{ActiveTheme, motion};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

/// What a [`TagInput`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum TagInputEvent {
    /// The tags after an add or remove. Not emitted by [`TagInput::set_value`].
    Change(Vec<SharedString>),
}

type Callback = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

const PLACEMENT: Placement = Placement { side: Side::Bottom, align: Align::Start, offset: 6., align_offset: 0., margin: 8. };
/// Web `py-1.5` / `gap-1.5`.
const PAD_Y: f32 = 6.;
const GAP: f32 = 6.;
/// Web `min-w-16` on the input.
const INPUT_MIN_WIDTH: f32 = 64.;

/// Free-form tags. An entity, created once:
///
/// ```ignore
/// let tags = cx.new(|cx| TagInput::new("labels", window, cx).default_value(["billing"]).suggestions(["backend", "docs"]));
/// ```
pub struct TagInput {
    id: ElementId,
    tags: Vec<SharedString>,
    suggestions: Vec<SharedString>,
    placeholder: SharedString,
    max: Option<usize>,
    disabled: bool,
    validation: Validation,
    state: Option<ControlState>,
    default_open: bool,
    initialized: bool,
    input: Entity<InputState>,
    text: SharedString,
    /// Escape closed the suggestions; typing or refocusing reopens them.
    dismissed: bool,
    open: Option<OverlayId>,
    list: Entity<OptionList>,
    anchor: Anchor,
    grow: Grow,
    editor: EditorSync,
    /// Tags already shown once: only tags added later pop in.
    seen: HashSet<SharedString>,
    on_change: Option<Callback>,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<TagInputEvent> for TagInput {}

impl TagInput {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        keys::ensure(cx);
        let id = id.into();
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        let anchor = Anchor::new();
        let this = cx.entity().downgrade();
        let list = cx.new(|_| {
            OptionList::new((id.clone(), "hz-tag-suggestions"), RowStyle::Plain, anchor.clone(), move |index, window, cx| {
                let _ = this.update(cx, |tags, cx| tags.add_offered(index, window, cx));
            })
        });
        TagInput {
            id,
            tags: Vec::new(),
            suggestions: Vec::new(),
            placeholder: "Add tag…".into(),
            max: None,
            disabled: false,
            validation: Validation::None,
            state: None,
            default_open: false,
            initialized: false,
            input,
            text: SharedString::default(),
            dismissed: false,
            open: None,
            list,
            anchor,
            grow: Grow::default(),
            editor: EditorSync::default(),
            seen: HashSet::new(),
            on_change: None,
            _subscriptions: [subscription],
        }
    }

    pub fn default_value<T: Into<SharedString>>(mut self, tags: impl IntoIterator<Item = T>) -> Self {
        self.tags = tags.into_iter().map(Into::into).collect();
        self
    }

    /// Offered below the input while focused (tags already added and non-matching ones are left out).
    pub fn suggestions<T: Into<SharedString>>(mut self, suggestions: impl IntoIterator<Item = T>) -> Self {
        self.suggestions = suggestions.into_iter().map(Into::into).collect();
        self
    }

    /// Shown while there are no tags (default "Add tag…").
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// At most this many tags; at the limit nothing is offered or added.
    pub fn max(mut self, max: usize) -> Self {
        self.max = Some(max);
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

    /// Shows the suggestion tray after the first frame without focus (docs, screenshots).
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&[SharedString], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> &[SharedString] {
        &self.tags
    }

    /// The typed text.
    pub fn text(&self) -> SharedString {
        self.text.clone()
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The suggestions on offer right now.
    pub fn offered(&self) -> Vec<SharedString> {
        if self.full() || self.disabled {
            return Vec::new();
        }
        let query = self.text.trim().to_lowercase();
        self.suggestions.iter().filter(|s| !self.taken(s) && s.to_lowercase().contains(&query)).cloned().collect()
    }

    /// The highlighted suggestion.
    pub fn highlighted(&self, cx: &App) -> Option<SharedString> {
        let index = self.list.read(cx).highlight()?;
        self.offered().get(index).cloned()
    }

    /// Replaces the tags (controlled use). Emits nothing.
    pub fn set_value(&mut self, tags: Vec<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        if self.tags != tags {
            self.tags = tags;
            self.sync_suggestions(window, cx);
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.sync_suggestions(window, cx);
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

    /// The gpui-base editing state of the inline input.
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    fn full(&self) -> bool {
        self.max.is_some_and(|max| self.tags.len() >= max)
    }

    fn taken(&self, tag: &str) -> bool {
        let tag = tag.to_lowercase();
        self.tags.iter().any(|t| t.to_lowercase() == tag)
    }

    fn emit_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(listener) = self.on_change.clone() {
            listener(&self.tags, window, cx);
        }
        cx.emit(TagInputEvent::Change(self.tags.clone()));
    }

    fn clear_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.text = SharedString::default();
        if !self.input.read(cx).value().is_empty() {
            self.input.update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    /// Adds `raw` (trimmed) unless empty, a duplicate or over the limit; the input clears either way (web `add`).
    pub fn add(&mut self, raw: &str, window: &mut Window, cx: &mut Context<Self>) {
        let tag = raw.trim();
        let accepted = !tag.is_empty() && !self.full() && !self.taken(tag);
        let tag: SharedString = tag.to_owned().into();
        self.clear_text(window, cx);
        self.list.update(cx, |list, cx| list.set_highlight(None, cx));
        if accepted {
            self.tags.push(tag);
            self.emit_change(window, cx);
        }
        self.sync_suggestions(window, cx);
        cx.notify();
    }

    pub fn remove(&mut self, tag: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.tags.len();
        self.tags.retain(|t| t != tag);
        if self.tags.len() != before {
            self.emit_change(window, cx);
            self.sync_suggestions(window, cx);
            cx.notify();
        }
    }

    fn add_offered(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tag) = self.offered().get(index).cloned() {
            self.add(&tag, window, cx);
        }
    }

    fn focused(&self, window: &Window, cx: &App) -> bool {
        self.input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Opens or closes the tray to match the web's `open = (focused || defaultOpen) && !dismissed && offered`.
    fn sync_suggestions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let offered = self.offered();
        let want = (self.focused(window, cx) || self.default_open) && !self.dismissed && !offered.is_empty();
        let rows = offered.into_iter().map(SelectOption::plain).collect();
        self.list.update(cx, |list, cx| list.set_rows(rows, Vec::new(), cx));
        match (want, self.open) {
            (true, None) => {
                let this = cx.entity().downgrade();
                let layer = Overlay::anchored(&self.anchor, self.list.clone())
                    .placement(PLACEMENT)
                    .take_focus(false)
                    .keep_open_on(&self.anchor)
                    // Web `onInteractOutside preventDefault`: the tray follows focus, not outside presses.
                    .close_on_outside_press(false)
                    .on_close(move |_, window, cx| {
                        let this = this.clone();
                        window.defer(cx, move |window, cx| {
                            let _ = this.update(cx, |tags, cx| {
                                if tags.open.is_some_and(|id| !overlay::is_open(id, window, cx)) {
                                    tags.open = None;
                                    tags.dismissed = true;
                                    cx.notify();
                                }
                            });
                        });
                    });
                self.open = overlay::open(layer, window, cx);
            }
            (false, Some(id)) => {
                self.open = None;
                overlay::close(id, window, cx);
            }
            _ => {}
        }
    }

    fn on_input_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let value = self.input.read(cx).value();
                if value == self.text {
                    return;
                }
                // Comma adds what precedes it (web: the `,` key adds and is not typed).
                if let Some((before, _)) = value.split_once(',') {
                    let before = before.to_owned();
                    self.add(&before, window, cx);
                    return;
                }
                self.text = value;
                self.dismissed = false;
                self.list.update(cx, |list, cx| list.set_highlight(None, cx));
                self.sync_suggestions(window, cx);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                let active = self.open.and_then(|_| self.highlighted(cx));
                let text = active.unwrap_or_else(|| self.text.clone());
                self.add(&text, window, cx);
            }
            InputEvent::Focus => {
                self.dismissed = false;
                self.sync_suggestions(window, cx);
                cx.notify();
            }
            InputEvent::Blur => {
                self.list.update(cx, |list, cx| list.set_highlight(None, cx));
                self.sync_suggestions(window, cx);
                cx.notify();
            }
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.open.is_some() {
            self.list.update(cx, |list, cx| list.move_highlight(delta, cx));
        }
    }

    fn on_up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed = false;
        self.sync_suggestions(window, cx);
        self.step(-1, cx);
    }

    fn on_down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed = false;
        self.sync_suggestions(window, cx);
        self.step(1, cx);
    }

    /// Escape closes the suggestions; with none open it goes on (a dialog closes).
    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            cx.propagate();
            return;
        }
        self.dismissed = true;
        self.list.update(cx, |list, cx| list.set_highlight(None, cx));
        self.sync_suggestions(window, cx);
    }

    /// Backspace in an empty input (the input lets it through only at the start of the text).
    fn on_remove_last(&mut self, _: &RemoveLast, window: &mut Window, cx: &mut Context<Self>) {
        if !self.text.is_empty() {
            cx.propagate();
            return;
        }
        if let Some(last) = self.tags.last().cloned() {
            self.remove(&last, window, cx);
        }
    }
}

impl Focusable for TagInput {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

/// `hz-animate-pop-in` on an added chip (dur-2): fades in from 2px above. Frames only for its 180ms.
fn pop_in(id: ElementId, chip: impl IntoElement, cx: &App) -> gpui::AnyElement {
    if motion::reduced(cx) {
        return chip.into_any_element();
    }
    let duration = Duration::from_secs_f32(cx.theme().duration.d2);
    div()
        .relative()
        .flex_none()
        .child(chip)
        .with_animation(id, Animation::new(duration).with_easing(gpui::ease_out_quint()), |this, t| {
            this.opacity(t).top(px(-2. * (1. - t)))
        })
        .into_any_element()
}

impl Render for TagInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let placeholder = if self.tags.is_empty() { self.placeholder.clone() } else { SharedString::default() };
        self.editor.sync_input(&self.input, &placeholder, window, cx);
        if !self.initialized {
            self.initialized = true;
            self.seen.extend(self.tags.iter().cloned());
            if self.default_open {
                let this = cx.entity().downgrade();
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |tags, cx| tags.sync_suggestions(window, cx));
                });
            }
        }
        let focused = self.focused(window, cx);
        let field_height = cx.theme().space.field;
        let line = cx.theme().text.md.line_height;
        let disabled = self.disabled;
        let subtle = cx.theme().color.fg_subtle;

        let chips: Vec<gpui::AnyElement> = self
            .tags
            .iter()
            .map(|tag| {
                let mut chip = Tag::new(tag.clone()).id((self.id.clone(), tag.clone()));
                if !disabled {
                    let this = cx.entity().downgrade();
                    let tag = tag.clone();
                    chip = chip.on_remove(move |_, window, cx| {
                        let _ = this.update(cx, |tags, cx| tags.remove(&tag, window, cx));
                    });
                }
                if self.seen.contains(tag) {
                    chip.into_any_element()
                } else {
                    pop_in((self.id.clone(), tag.clone()).into(), chip, cx)
                }
            })
            .collect();
        self.seen.extend(self.tags.iter().cloned());

        let input = div()
            .flex_1()
            .min_w(px(INPUT_MIN_WIDTH))
            .py(sp(2.))
            .h(px(line + 4.))
            .map(|this| {
                if disabled {
                    // No editor while disabled; the placeholder still shows when there are no tags.
                    this.when(self.tags.is_empty(), |this| {
                        this.child(Text::new(self.placeholder.clone()).size(TextSize::Md).color(subtle).truncate())
                    })
                } else {
                    this.key_context(keys::TAG_INPUT)
                        .on_action(cx.listener(Self::on_up))
                        .on_action(cx.listener(Self::on_down))
                        .on_action(cx.listener(Self::on_cancel))
                        .on_action(cx.listener(Self::on_remove_last))
                        .child(Input::new(&self.input))
                }
            });

        let content = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .content_center()
            .gap(sp(GAP))
            .px(sp(12.))
            .py(sp(PAD_Y))
            .min_h(px(field_height))
            .children(chips)
            .child(input);

        let press = cx.entity().downgrade();
        self.anchor.track(
            Well::new(self.id.clone())
                .height(Some(self.grow.height(field_height.max(2. * PAD_Y + line + 4.))))
                .focused(focused)
                .state(self.state)
                .validation(self.validation)
                .disabled(disabled)
                .on_press(move |window, cx| {
                    if let Some(tags) = press.upgrade() {
                        let handle = tags.read(cx).focus_handle(cx);
                        handle.focus(window, cx);
                    }
                })
                .child(self.grow.content(content, cx.entity().downgrade())),
        )
    }
}
