//! `ShortcutInput`: records a keyboard shortcut (web `inputs/ShortcutInput.tsx`, GPUIX `inputs/ShortcutInput.tsx`).
//! Focus to record; held modifiers show live; a key with its modifiers becomes the value; Backspace clears; Escape
//! ends recording; Tab moves on.

use gpui::{
    Animation, AnimationExt, App, Context, ElementId, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, Keystroke, Modifiers, ModifiersChangedEvent, ParentElement, Render, SharedString,
    StyleRefinement, Styled, Subscription, Window, div, point, prelude::FluentBuilder, px,
};
use horizon_core::components::{Kbd, KbdSize, Text, TextSize};
use horizon_core::infra::field::{Validation, Well};
use horizon_core::interaction::ControlState;
use horizon_core::{ActiveTheme, motion};
use std::rc::Rc;
use std::time::Duration;

/// What a [`ShortcutInput`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum ShortcutInputEvent {
    /// A recorded (or cleared) shortcut. Not emitted by [`ShortcutInput::set_value`].
    Change(Vec<SharedString>),
}

type Callback = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// Web `min-w-40`.
const MIN_WIDTH: f32 = 160.;

/// Web modifier order: ⌘ ⌥ ⌃ ⇧.
fn modifier_labels(modifiers: &Modifiers) -> Vec<SharedString> {
    let mut labels = Vec::with_capacity(4);
    if modifiers.platform {
        labels.push("⌘".into());
    }
    if modifiers.alt {
        labels.push("⌥".into());
    }
    if modifiers.control {
        labels.push("⌃".into());
    }
    if modifiers.shift {
        labels.push("⇧".into());
    }
    labels
}

/// The physical key's label (GPUI reports the unmodified key: `cmd-shift-p` is `p`, not `P` or `π`).
fn key_label(keystroke: &Keystroke) -> SharedString {
    let key = keystroke.key.as_str();
    match key {
        "space" => "Space".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "enter" => "↵".into(),
        "tab" => "⇥".into(),
        "delete" => "⌦".into(),
        "backspace" => "⌫".into(),
        "escape" => "Esc".into(),
        _ if key.chars().count() == 1 => key.to_uppercase().into(),
        // f1..f12, home, end, pageup, ..: capitalised.
        _ => {
            let mut chars = key.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect::<String>()).unwrap_or_default().into()
        }
    }
}

/// Records a keyboard shortcut. An entity, created once:
///
/// ```ignore
/// let input = cx.new(|cx| ShortcutInput::new("find-action", window, cx).default_value(["⌘", "⇧", "A"]));
/// ```
pub struct ShortcutInput {
    id: ElementId,
    value: Vec<SharedString>,
    /// Modifiers held while recording, shown instead of the value.
    held: Vec<SharedString>,
    placeholder: SharedString,
    disabled: bool,
    validation: Validation,
    state: Option<ControlState>,
    focus: FocusHandle,
    on_change: Option<Callback>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<ShortcutInputEvent> for ShortcutInput {}

impl ShortcutInput {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        // The focused look must repaint even inside a cached parent; leaving drops the held modifiers.
        let on_focus = cx.on_focus(&focus, window, |_, _, cx| cx.notify());
        let on_blur = cx.on_blur(&focus, window, |input, _, cx| {
            input.held.clear();
            cx.notify();
        });
        ShortcutInput {
            id: id.into(),
            value: Vec::new(),
            held: Vec::new(),
            placeholder: "Not set".into(),
            disabled: false,
            validation: Validation::None,
            state: None,
            focus,
            on_change: None,
            _subscriptions: [on_focus, on_blur],
        }
    }

    pub fn default_value<K: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.value = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Shown while unset (default "Not set").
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

    /// Static hover or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&[SharedString], &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> &[SharedString] {
        &self.value
    }

    /// The keys shown right now: held modifiers while recording, else the value.
    pub fn shown(&self) -> &[SharedString] {
        if self.held.is_empty() { &self.value } else { &self.held }
    }

    /// Replaces the shortcut (controlled use). Emits nothing.
    pub fn set_value(&mut self, keys: Vec<SharedString>, cx: &mut Context<Self>) {
        if self.value != keys {
            self.value = keys;
            cx.notify();
        }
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
            self.focus.focus(window, cx);
        }
    }

    fn commit(&mut self, keys: Vec<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        self.held.clear();
        cx.notify();
        if self.value != keys {
            self.value = keys;
            if let Some(listener) = self.on_change.clone() {
                listener(&self.value, window, cx);
            }
            cx.emit(ShortcutInputEvent::Change(self.value.clone()));
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let keystroke = &event.keystroke;
        let mods = modifier_labels(&keystroke.modifiers);
        match keystroke.key.as_str() {
            // Bare Escape ends recording.
            "escape" if mods.is_empty() => {
                self.held.clear();
                window.blur(cx);
                cx.notify();
            }
            // Tab moves on (Root's focus cycling handles it when it is bound; never record it).
            "tab" => return,
            "backspace" if mods.is_empty() => self.commit(Vec::new(), window, cx),
            _ => {
                let mut keys = mods;
                keys.push(key_label(keystroke));
                self.commit(keys, window, cx);
            }
        }
        cx.stop_propagation();
    }

    fn on_modifiers_changed(&mut self, event: &ModifiersChangedEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let held = modifier_labels(&event.modifiers);
        if held != self.held {
            self.held = held;
            cx.notify();
        }
    }
}

impl Focusable for ShortcutInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// The recording pulse (`hz-animate-ring-pulse`: a 0 → 6px accent ring fading from 45%, 1.6s, repeating), alone in a
/// small cached view so its frames repaint nothing else.
struct RingPulse {
    radius: f32,
}

impl Render for RingPulse {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = cx.theme().color.accent;
        let radius = self.radius;
        let ring = div().absolute().inset_0().rounded(px(radius));
        if motion::reduced(cx) {
            return ring.into_any_element();
        }
        ring.with_animation("hz-ring-pulse", Animation::new(Duration::from_millis(1600)).repeat(), move |ring, t| {
            // `--hz-ease-out`: cubic-bezier(0.2, 0.8, 0.2, 1), close to an ease-out cubic.
            let t = 1. - (1. - t).powi(3);
            ring.shadow(vec![gpui::BoxShadow {
                color: accent.opacity(0.45 * (1. - t)),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(6. * t),
                inset: false,
            }])
        })
        .into_any_element()
    }
}

impl Render for ShortcutInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = !self.disabled && self.focus.is_focused(window);
        let radius = cx.theme().radius.field;
        let pulse = focused.then(|| {
            motion::isolated(
                (self.id.clone(), "hz-ring-pulse"),
                StyleRefinement::default().absolute().inset_0(),
                window,
                cx,
                |_| RingPulse { radius },
                |view: &mut RingPulse| std::mem::replace(&mut view.radius, radius) != radius,
            )
        });
        let theme = cx.theme();
        let shown = self.shown().to_vec();
        let (hint, hint_color) =
            if focused { ("Press keys…".into(), theme.color.fg_muted) } else { (self.placeholder.clone(), theme.color.fg_subtle) };
        let hit = div()
            .id("hz-shortcut-input")
            .debug_selector(|| "hz-shortcut-input".into())
            .absolute()
            .inset_0()
            .when(!self.disabled, |this| {
                this.track_focus(&self.focus)
                    .cursor_pointer()
                    .on_key_down(cx.listener(Self::on_key_down))
                    .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            });
        div().flex().flex_col().flex_none().min_w(px(MIN_WIDTH)).child(
            Well::new(self.id.clone())
                .focused(focused)
                .state(self.state)
                .validation(self.validation)
                .disabled(self.disabled)
                .children(pulse)
                .map(|this| {
                    if shown.is_empty() {
                        this.child(Text::new(hint).size(TextSize::Md).color(hint_color))
                    } else {
                        this.child(Kbd::new(shown).size(KbdSize::Md))
                    }
                })
                .child(hit),
        )
    }
}
