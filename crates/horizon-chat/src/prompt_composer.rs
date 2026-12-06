//! `PromptComposer` (web `ai/PromptComposer.tsx`, GPUIX `ai/PromptComposer.tsx`): the message box. A tray with an
//! auto-growing text well, attachment chips, a slash-command menu and an @-mention menu, a model picker and
//! Send/Stop.
//!
//! The stateful component pattern (core `TextField`, `references/infra.md`): an entity created once that owns a
//! gpui-base `TextareaState` (editing, selection, IME, undo) and paints the HorizonUI look around it. Typing notifies
//! the editor, which re-renders this view and its ancestors only; the completion menu is its own entity in an overlay
//! layer, so moving its highlight re-renders the menu alone.
//!
//! Keys (web `onKeyDown`): Enter sends (Shift+Enter is a new line; busy, Enter does nothing); with a menu open,
//! Up/Down move its highlight (wrapping), Enter or Tab choose, Escape dismisses it until the text or caret changes.
//! A "/command" completes at the start of a line, an "@mention" after whitespace; choosing a mention also adds an
//! attachment chip (the text and the chip are independent).

use horizon_core::sp;
use crate::chips::AttachmentChip;
use crate::look::{AiLabel, ai_glow, ai_ring_layers};
use crate::model_picker::{DEFAULT_MODEL_ID, ModelOption, ModelPicker};
use crate::types::Attachment;
use gpui::{
    Animation, AnimationExt, AnyElement, App, AppContext, ClickEvent, Context, ElementId, Entity, EventEmitter,
    FocusHandle, Focusable, Global, InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement,
    PathPromptOptions, Render, ScrollHandle, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    Subscription, Window, actions, div, ease_out_quint, prelude::FluentBuilder, px,
};
use gpui_base::input::{InputEditorStyle, InputEvent, Textarea, TextareaState};
use horizon_core::components::text::web_text;
use horizon_core::components::{FileIcon, FileKind, Icon, IconName, IconButton, ButtonVariant, Text, TextSize, file_kind_from_name};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::field::well_shadows;
use horizon_core::infra::list::ListRow;
use horizon_core::infra::overlay::{self, CloseReason, Overlay, OverlayId};
use horizon_core::{ActiveTheme, ControlState, Size, Surface, ThemeName, motion};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

actions!(horizon_chat_composer, [
    /// Up with a completion menu open.
    MenuUp,
    /// Down with a completion menu open.
    MenuDown,
    /// Tab with a completion menu open: choose the highlighted item.
    MenuAccept,
    /// Escape with a completion menu open: dismiss it.
    MenuDismiss,
    /// Enter (no Shift): choose the highlighted completion, else send (nothing while busy). Shift+Enter stays the
    /// editor's new line.
    Send,
]);

const CONTEXT: &str = "HzPromptComposer";

struct KeysBound;
impl Global for KeysBound {}

/// Binds the menu keys once. They sit at the editor's own depth (`HzPromptComposer > Input`, registered after
/// gpui-base's `Input` bindings, so they win); with no menu open they propagate to the editor's binding for the key.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let context = Some("HzPromptComposer > Input");
    cx.bind_keys([
        KeyBinding::new("up", MenuUp, context),
        KeyBinding::new("down", MenuDown, context),
        KeyBinding::new("tab", MenuAccept, context),
        KeyBinding::new("escape", MenuDismiss, context),
        KeyBinding::new("enter", Send, context),
    ]);
}

/// A slash command (web `SlashCommand`). `icon` defaults to the slash glyph.
#[derive(Clone, Debug, PartialEq)]
pub struct SlashCommand {
    pub name: SharedString,
    pub description: SharedString,
    pub icon: Option<IconName>,
}

impl SlashCommand {
    pub fn new(name: impl Into<SharedString>, description: impl Into<SharedString>) -> Self {
        SlashCommand { name: name.into(), description: description.into(), icon: None }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// An @-mention target (web `MentionItem`): a file or symbol. `kind` defaults to the label's extension.
#[derive(Clone, Debug, PartialEq)]
pub struct MentionItem {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: Option<FileKind>,
    pub detail: Option<SharedString>,
}

impl MentionItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        MentionItem { id: id.into(), label: label.into(), kind: None, detail: None }
    }

    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

const fn command(name: &'static str, description: &'static str) -> SlashCommand {
    SlashCommand { name: SharedString::new_static(name), description: SharedString::new_static(description), icon: None }
}

const fn mention(id: &'static str, label: &'static str, kind: FileKind, detail: Option<&'static str>) -> MentionItem {
    MentionItem {
        id: SharedString::new_static(id),
        label: SharedString::new_static(label),
        kind: Some(kind),
        detail: match detail {
            Some(detail) => Some(SharedString::new_static(detail)),
            None => None,
        },
    }
}

/// Web `DEMO_COMMANDS` (`ai/fixtures.ts`).
pub const DEMO_COMMANDS: &[SlashCommand] = &[
    command("explain", "Explain the selected code"),
    command("fix", "Fix the failing test or error"),
    command("test", "Write tests for this file"),
    command("refactor", "Restructure without changing behaviour"),
    command("doc", "Document the public API"),
];

/// Web `DEMO_MENTIONS` (`ai/fixtures.ts`).
pub const DEMO_MENTIONS: &[MentionItem] = &[
    mention("m-invoice", "InvoiceService.kt", FileKind::Kotlin, Some("billing/")),
    mention("m-invoice-test", "InvoiceServiceTest.kt", FileKind::Kotlin, Some("billing/test/")),
    mention("m-rate", "RateTable.kt", FileKind::Kotlin, Some("billing/")),
    mention("m-ledger", "LedgerRepository.kt", FileKind::Kotlin, Some("ledger/")),
    mention("m-missing", "MissingRateException.kt", FileKind::Kotlin, Some("billing/")),
    mention("m-config", "build.config", FileKind::Config, Some("billing/")),
    mention("m-readme", "README.md", FileKind::Md, None),
    mention("m-lookup", "RateTable.lookup", FileKind::Kotlin, Some("function")),
];

/// `rounded`: a tray with a text well and a toolbar row. `pill`: one compact row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ComposerVariant {
    #[default]
    Rounded,
    Pill,
}

/// What Send hands to `on_submit` (web `onSubmit` payload).
#[derive(Clone, Debug, PartialEq)]
pub struct PromptSubmit {
    /// Trimmed.
    pub text: SharedString,
    pub attachments: Vec<Attachment>,
    pub model: Option<SharedString>,
}

/// What a [`PromptComposer`] reports to subscribers; the same moments as its `on_*` callbacks.
#[derive(Clone, Debug, PartialEq)]
pub enum PromptComposerEvent {
    /// The user edited the text. Not emitted by [`PromptComposer::set_value`].
    Change(SharedString),
    Submit(PromptSubmit),
    Stop,
    /// The user added or removed attachments. Not emitted by [`PromptComposer::set_attachments`].
    AttachmentsChange(Vec<Attachment>),
    /// The user chose another model. Not emitted by [`PromptComposer::set_model`].
    ModelChange(SharedString),
}

type TextCallback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SubmitCallback = Rc<dyn Fn(&PromptSubmit, &mut Window, &mut App)>;
type StopCallback = Rc<dyn Fn(&mut Window, &mut App)>;
type AttachmentsCallback = Rc<dyn Fn(&[Attachment], &mut Window, &mut App)>;
type Slot = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Web `minRows={1} maxRows={10}`.
const MIN_ROWS: usize = 1;
const MAX_ROWS: usize = 10;
/// Web `opacity-45` (`DISABLED`).
const DISABLED_OPACITY: f32 = 0.45;
/// The send hint hides when the tray's content box is narrower than `26rem` (web `@max-[26rem]:hidden`).
const HINT_MIN_WIDTH: f32 = 416.;
/// Tray padding: the web's 1px transparent border plus `p-3` (rounded) or `px-2 py-1.5` (pill).
const TRAY_PAD: f32 = 13.;
const PILL_PAD_X: f32 = 9.;
const PILL_PAD_Y: f32 = 7.;
/// Menu: Radix `side="top" align="start" sideOffset={8} collisionPadding={8}`, `max-h-64`, tray `p-2`.
const MENU_PLACEMENT: Placement = Placement { side: Side::Top, align: Align::Start, offset: 8., align_offset: 0., margin: 8. };
const MENU_MAX_HEIGHT: f32 = 256.;
/// Web `hz-animate-ring-pulse`: 1.6 s, a ring growing 0 → 6px while fading from 45% `ai-2`.
const PULSE: Duration = Duration::from_millis(1600);
const PULSE_SPREAD: f32 = 6.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TriggerKind {
    Slash,
    Mention,
}

/// What the caret is completing (web `Trigger`): byte offsets into the text.
#[derive(Clone, Debug, PartialEq)]
struct Trigger {
    kind: TriggerKind,
    query: String,
    start: usize,
    end: usize,
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Web `detect`: a "/command" filling the caret's line up to the caret (`^/([\w-]*)$`), or an "@mention" after
/// whitespace or at the start (`(?:^|\s)@([\w./-]*)$`).
fn detect(text: &str, caret: usize) -> Option<Trigger> {
    let before = text.get(..caret)?;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    if let Some(query) = before[line_start..].strip_prefix('/')
        && query.chars().all(|c| is_word(c) || c == '-')
    {
        return Some(Trigger { kind: TriggerKind::Slash, query: query.to_owned(), start: line_start, end: caret });
    }
    let run = before.len() - before.trim_end_matches(|c: char| is_word(c) || matches!(c, '.' | '/' | '-')).len();
    let at = before.len() - run;
    let head = before[..at].strip_suffix('@')?;
    if head.chars().next_back().is_none_or(char::is_whitespace) {
        return Some(Trigger { kind: TriggerKind::Mention, query: before[at..].to_owned(), start: at - 1, end: caret });
    }
    None
}

/// The completion menu's rows.
#[derive(Clone, Debug, PartialEq)]
enum MenuItems {
    Slash(Vec<SlashCommand>),
    Mention(Vec<MentionItem>),
}

impl MenuItems {
    fn len(&self) -> usize {
        match self {
            MenuItems::Slash(items) => items.len(),
            MenuItems::Mention(items) => items.len(),
        }
    }
}

/// Web `formatSize`.
fn format_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.)
    } else {
        format!("{} KB", ((bytes as f64 / 1024.).round() as u64).max(1))
    }
}

/// The message box. An entity, created once:
///
/// ```ignore
/// let composer = cx.new(|cx| {
///     PromptComposer::new("composer", window, cx)
///         .commands(DEMO_COMMANDS).mentions(DEMO_MENTIONS).models(DEFAULT_MODELS)
///         .on_submit(|submit, _, _| println!("{}", submit.text))
/// });
/// // render: .child(composer.clone())   controlled: composer.update(cx, |c, cx| c.set_value("x", window, cx))
/// ```
///
/// Text, attachments and model are uncontrolled by default; owners that control them call the `set_*` methods when
/// their model changes (nothing is echoed back) and update their model from the callbacks.
pub struct PromptComposer {
    id: ElementId,
    input: Entity<TextareaState>,
    /// The text as last reported (or set).
    value: SharedString,
    pending_value: Option<SharedString>,
    placeholder: Option<SharedString>,
    assistant_name: SharedString,
    attachments: Vec<Attachment>,
    /// Files picked so far: the next picked file's id is `picked-file-<n + 1>`.
    picked_files: u64,
    commands: Rc<[SlashCommand]>,
    mentions: Rc<[MentionItem]>,
    models: Rc<[ModelOption]>,
    model: Option<SharedString>,
    variant: ComposerVariant,
    busy: bool,
    disabled: bool,
    state: Option<ControlState>,
    context_meter: Option<Slot>,
    /// The tray: anchors the menu (and sizes it), and gives the container width for the send hint.
    tray: Anchor,
    /// Tracked by the tray: focus anywhere inside it shows the AI ring (web `focus-within`).
    tray_focus: FocusHandle,
    /// Focus handles of the chips' remove buttons, so a removal can hand focus to a neighbour.
    remove_focus: HashMap<SharedString, FocusHandle>,
    menu: Entity<CompletionMenu>,
    menu_layer: Option<OverlayId>,
    trigger: Option<Trigger>,
    /// `(text, caret)` the menu was last synced for.
    synced: Option<(SharedString, usize)>,
    /// `(text, caret)` at which the user dismissed the menu (web `dismissed`).
    dismissed: Option<(SharedString, usize)>,
    /// Theme the editor style was projected for, and the placeholder handed to the editor.
    styled_for: Option<(ThemeName, bool)>,
    applied_placeholder: Option<SharedString>,
    initialized: bool,
    on_change: Option<TextCallback>,
    on_submit: Option<SubmitCallback>,
    on_stop: Option<StopCallback>,
    on_attachments_change: Option<AttachmentsCallback>,
    on_model_change: Option<TextCallback>,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<PromptComposerEvent> for PromptComposer {}

impl PromptComposer {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let input = cx.new(|cx| TextareaState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        let this = cx.entity().downgrade();
        let tray = Anchor::new();
        let menu_anchor = tray.clone();
        let menu = cx.new(|_| CompletionMenu {
            items: MenuItems::Slash(Vec::new()),
            active: 0,
            anchor: menu_anchor,
            scroll: ScrollHandle::new(),
            on_choose: Rc::new(move |index, window, cx| {
                let _ = this.update(cx, |composer, cx| composer.choose(index, window, cx));
            }),
        });
        PromptComposer {
            id: id.into(),
            input,
            value: SharedString::default(),
            pending_value: None,
            placeholder: None,
            assistant_name: SharedString::new_static("Apollo"),
            attachments: Vec::new(),
            commands: Rc::from([]),
            mentions: Rc::from([]),
            picked_files: 0,
            models: Rc::from([]),
            model: None,
            variant: ComposerVariant::Rounded,
            busy: false,
            disabled: false,
            state: None,
            context_meter: None,
            tray,
            tray_focus: cx.focus_handle(),
            remove_focus: HashMap::new(),
            menu,
            menu_layer: None,
            trigger: None,
            synced: None,
            dismissed: None,
            styled_for: None,
            applied_placeholder: None,
            initialized: false,
            on_change: None,
            on_submit: None,
            on_stop: None,
            on_attachments_change: None,
            on_model_change: None,
            _subscriptions: [subscription],
        }
    }

    /// The initial text; the caret starts at its end.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value = value.clone();
        self.pending_value = Some(value);
        self
    }

    /// Default: "Ask {assistant} to change code, explain, or run a task…".
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The assistant's display name (default "Apollo"): placeholder and busy label.
    pub fn assistant_name(mut self, name: impl Into<SharedString>) -> Self {
        self.assistant_name = name.into();
        self
    }

    pub fn attachments(mut self, attachments: impl IntoIterator<Item = Attachment>) -> Self {
        self.attachments = attachments.into_iter().collect();
        self
    }

    /// Offered when a line starts with "/".
    pub fn commands(mut self, commands: impl Into<Rc<[SlashCommand]>>) -> Self {
        self.commands = commands.into();
        self
    }

    /// Offered after "@".
    pub fn mentions(mut self, mentions: impl Into<Rc<[MentionItem]>>) -> Self {
        self.mentions = mentions.into();
        self
    }

    /// The models of the embedded picker (none: no picker). The model starts on `DEFAULT_MODEL_ID` when listed,
    /// else the first.
    pub fn models(mut self, models: impl Into<Rc<[ModelOption]>>) -> Self {
        self.models = models.into();
        self
    }

    /// The chosen model id.
    pub fn model(mut self, id: impl Into<SharedString>) -> Self {
        self.model = Some(id.into());
        self
    }

    pub fn variant(mut self, variant: ComposerVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The agent is working: Send becomes Stop, the tray shows the AI border (pulsing), Enter does not send.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Static focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    /// Toolbar slot, e.g. a compact `ContextMeter`.
    pub fn context_meter<E: IntoElement>(mut self, build: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.context_meter = Some(Rc::new(move |window, cx| build(window, cx).into_any_element()));
        self
    }

    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    pub fn on_submit(mut self, listener: impl Fn(&PromptSubmit, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(listener));
        self
    }

    pub fn on_stop(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(listener));
        self
    }

    pub fn on_attachments_change(mut self, listener: impl Fn(&[Attachment], &mut Window, &mut App) + 'static) -> Self {
        self.on_attachments_change = Some(Rc::new(listener));
        self
    }

    pub fn on_model_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_model_change = Some(Rc::new(listener));
        self
    }

    pub fn value(&self) -> SharedString {
        self.value.clone()
    }

    pub fn attachments_list(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The chosen model id (`None` without models).
    pub fn current_model(&self) -> Option<SharedString> {
        self.model
            .clone()
            .or_else(|| self.models.iter().find(|m| m.id.as_ref() == DEFAULT_MODEL_ID).map(|m| m.id.clone()))
            .or_else(|| self.models.first().map(|m| m.id.clone()))
    }

    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// A completion menu is open.
    pub fn is_menu_open(&self) -> bool {
        self.menu_layer.is_some()
    }

    /// The highlighted completion while a menu is open: the command name or the mention id.
    pub fn highlighted(&self, cx: &App) -> Option<SharedString> {
        self.menu_layer?;
        let menu = self.menu.read(cx);
        match &menu.items {
            MenuItems::Slash(items) => items.get(menu.active).map(|c| c.name.clone()),
            MenuItems::Mention(items) => items.get(menu.active).map(|m| m.id.clone()),
        }
    }

    /// Replaces the text (controlled use); the caret goes to its end. Emits nothing.
    pub fn set_value(&mut self, value: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let value = value.into();
        self.pending_value = None;
        self.apply_value(value, window, cx);
        cx.notify();
    }

    pub fn set_attachments(&mut self, attachments: Vec<Attachment>, cx: &mut Context<Self>) {
        if self.attachments != attachments {
            self.attachments = attachments;
            cx.notify();
        }
    }

    pub fn set_model(&mut self, id: impl Into<SharedString>, cx: &mut Context<Self>) {
        let id = Some(id.into());
        if self.model != id {
            self.model = id;
            cx.notify();
        }
    }

    pub fn set_busy(&mut self, busy: bool, cx: &mut Context<Self>) {
        if self.busy != busy {
            self.busy = busy;
            cx.notify();
        }
    }

    pub fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            self.input.update(cx, |input, cx| input.set_disabled(disabled, cx));
            self.sync_menu(window, cx);
            cx.notify();
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if !self.disabled {
            self.input.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    /// The gpui-base editing state (selection, caret).
    pub fn input(&self) -> &Entity<TextareaState> {
        &self.input
    }

    /// Puts `value` in the editor with the caret at its end (no change event).
    fn apply_value(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.value = value.clone();
        let end = value.len();
        self.input.update(cx, |input, cx| {
            input.set_value(value, window, cx);
            input.set_selected_range(end..end, cx);
        });
        self.sync_menu(window, cx);
    }

    fn caret(&self, cx: &App) -> usize {
        self.input.read(cx).cursor()
    }

    fn can_send(&self) -> bool {
        !self.disabled && (!self.value.trim().is_empty() || !self.attachments.is_empty())
    }

    fn on_input_event(&mut self, _: &Entity<TextareaState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let value = self.input.read(cx).value();
                if value == self.value {
                    return;
                }
                self.value = value.clone();
                self.dismissed = None;
                self.sync_menu(window, cx);
                cx.notify();
                if let Some(listener) = self.on_change.clone() {
                    listener(&value, window, cx);
                }
                cx.emit(PromptComposerEvent::Change(value));
            }
            InputEvent::PressEnter { .. } => {}
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
        }
    }

    /// Opens, updates or closes the completion menu for the current text and caret.
    fn sync_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = (self.value.clone(), self.caret(cx));
        let trigger = if self.disabled { None } else { detect(&key.0, key.1) };
        let items = trigger.as_ref().map(|trigger| {
            let query = trigger.query.to_lowercase();
            match trigger.kind {
                TriggerKind::Slash => MenuItems::Slash(
                    self.commands.iter().filter(|c| c.name.to_lowercase().starts_with(&query)).cloned().collect(),
                ),
                TriggerKind::Mention => MenuItems::Mention(
                    self.mentions.iter().filter(|m| m.label.to_lowercase().contains(&query)).cloned().collect(),
                ),
            }
        });
        let open = items.as_ref().is_some_and(|items| items.len() > 0) && self.dismissed.as_ref() != Some(&key);
        // A new query (or kind) starts the highlight at the top (web `setActive(0)` on open / kind / query).
        let same_query = matches!((&self.trigger, &trigger), (Some(a), Some(b)) if a.kind == b.kind && a.query == b.query);
        self.synced = Some(key);
        self.trigger = trigger;
        match (open, items) {
            (true, Some(items)) => {
                let reset = self.menu_layer.is_none() || !same_query;
                self.menu.update(cx, |menu, cx| menu.set_items(items, reset, cx));
                if self.menu_layer.is_none() {
                    self.open_menu(window, cx);
                }
            }
            _ => self.close_menu(window, cx),
        }
    }

    fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        let layer = Overlay::anchored(&self.tray, self.menu.clone())
            .placement(MENU_PLACEMENT)
            .take_focus(false)
            .keep_open_on(&self.tray)
            .on_close(move |reason, window, cx| {
                // Deferred: closing may run inside this entity's update.
                let this = this.clone();
                window.defer(cx, move |window, cx| {
                    let _ = this.update(cx, |composer, cx| composer.on_menu_closed(reason, window, cx));
                });
            });
        self.menu_layer = overlay::open(layer, window, cx);
        cx.notify();
    }

    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.menu_layer.take() {
            overlay::close(id, window, cx);
            cx.notify();
        }
    }

    /// The layer closed by an outside press or Escape: the menu stays dismissed until the text or caret changes.
    fn on_menu_closed(&mut self, reason: CloseReason, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.menu_layer else { return };
        if overlay::is_open(id, window, cx) {
            return;
        }
        self.menu_layer = None;
        if reason != CloseReason::Programmatic {
            self.dismissed = self.synced.clone();
        }
        cx.notify();
    }

    /// Web `choose`: replaces the trigger with "/name " or "@Label " (caret after it); a mention also adds its chip.
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(trigger) = self.trigger.clone() else { return };
        let (insert, attachment) = match &self.menu.read(cx).items {
            MenuItems::Slash(items) => match items.get(index) {
                Some(command) => (format!("/{} ", command.name), None),
                None => return,
            },
            MenuItems::Mention(items) => match items.get(index) {
                Some(m) => {
                    let mut attachment = Attachment::new(m.id.clone(), m.label.clone());
                    attachment.kind = m.kind;
                    (format!("@{} ", m.label), Some(attachment))
                }
                None => return,
            },
        };
        if let Some(attachment) = attachment
            && !self.attachments.iter().any(|a| a.id == attachment.id)
        {
            let mut next = self.attachments.clone();
            next.push(attachment);
            self.change_attachments(next, window, cx);
        }
        self.input.update(cx, |input, cx| {
            input.set_selected_range(trigger.start..trigger.end, cx);
            input.replace(insert, window, cx);
        });
        self.focus(window, cx);
    }

    fn change_attachments(&mut self, attachments: Vec<Attachment>, window: &mut Window, cx: &mut Context<Self>) {
        self.attachments = attachments;
        cx.notify();
        if let Some(listener) = self.on_attachments_change.clone() {
            listener(&self.attachments, window, cx);
        }
        cx.emit(PromptComposerEvent::AttachmentsChange(self.attachments.clone()));
    }

    /// Removing a chip would drop focus: hand it to the next chip's remove button, else the previous one, else the
    /// text.
    fn remove(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.attachments.iter().position(|a| &a.id == id) else { return };
        let neighbour = self.attachments.get(index + 1).or_else(|| index.checked_sub(1).and_then(|i| self.attachments.get(i)));
        let target = neighbour.and_then(|a| self.remove_focus.get(&a.id).cloned());
        let mut next = self.attachments.clone();
        next.remove(index);
        self.remove_focus.remove(id);
        self.change_attachments(next, window, cx);
        match target {
            Some(handle) => handle.focus(window, cx),
            None => self.focus(window, cx),
        }
    }

    /// Web `submit`: reports the trimmed text, the attachments and the model, then clears text and attachments.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || !self.can_send() {
            return;
        }
        let submit = PromptSubmit {
            text: self.value.trim().to_owned().into(),
            attachments: self.attachments.clone(),
            model: self.current_model(),
        };
        if let Some(listener) = self.on_submit.clone() {
            listener(&submit, window, cx);
        }
        cx.emit(PromptComposerEvent::Submit(submit));
        if !self.value.is_empty() {
            self.apply_value(SharedString::default(), window, cx);
            if let Some(listener) = self.on_change.clone() {
                listener(&self.value, window, cx);
            }
            cx.emit(PromptComposerEvent::Change(SharedString::default()));
        }
        if !self.attachments.is_empty() {
            self.change_attachments(Vec::new(), window, cx);
        }
        cx.notify();
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(listener) = self.on_stop.clone() {
            listener(window, cx);
        }
        cx.emit(PromptComposerEvent::Stop);
    }

    fn choose_model(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.model = Some(id.clone());
        cx.notify();
        if let Some(listener) = self.on_model_change.clone() {
            listener(id, window, cx);
        }
        cx.emit(PromptComposerEvent::ModelChange(id.clone()));
    }

    /// Web `insertAt`: "@" at the caret (after a space when the caret follows a non-space), then the text keeps focus.
    fn insert_at(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let caret = self.caret(cx);
        let needs_space = self.value.get(..caret).and_then(|s| s.chars().next_back()).is_some_and(|c| !c.is_whitespace());
        let insert = if needs_space { " @" } else { "@" };
        self.input.update(cx, |input, cx| input.insert(insert, window, cx));
        self.focus(window, cx);
    }

    /// Web `attachFiles`: the platform file picker; picked files become chips (not already attached ones), with an
    /// opaque id (`picked-file-<n>`) and the absolute path in `Attachment::path`.
    fn attach_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let picked: Vec<Attachment> = paths
                .iter()
                .map(|path| {
                    let name = path.file_name().map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy()).into_owned();
                    let mut attachment = Attachment::new(SharedString::default(), name.clone()).path(path.clone());
                    attachment.kind = Some(file_kind_from_name(&name));
                    attachment.size = std::fs::metadata(path).ok().map(|m| format_size(m.len()).into());
                    attachment
                })
                .collect();
            let _ = this.update_in(cx, |composer, window, cx| {
                let mut next = composer.attachments.clone();
                for mut file in picked {
                    if next.iter().any(|a| a.path == file.path) {
                        continue;
                    }
                    composer.picked_files += 1;
                    file.id = format!("picked-file-{}", composer.picked_files).into();
                    next.push(file);
                }
                if next.len() != composer.attachments.len() {
                    composer.change_attachments(next, window, cx);
                }
            });
        })
        .detach();
    }

    fn on_menu_up(&mut self, _: &MenuUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step_menu(-1, cx);
    }

    fn on_menu_down(&mut self, _: &MenuDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step_menu(1, cx);
    }

    fn step_menu(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.menu_layer.is_none() {
            cx.propagate();
            return;
        }
        self.menu.update(cx, |menu, cx| menu.step(delta, cx));
    }

    fn on_menu_accept(&mut self, _: &MenuAccept, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_layer.is_none() {
            cx.propagate();
            return;
        }
        let active = self.menu.read(cx).active;
        self.choose(active, window, cx);
    }

    fn on_send(&mut self, _: &Send, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_layer.is_some() {
            let active = self.menu.read(cx).active;
            self.choose(active, window, cx);
        } else {
            self.submit(window, cx);
        }
    }

    fn on_menu_dismiss(&mut self, _: &MenuDismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_layer.is_none() {
            cx.propagate();
            return;
        }
        self.dismissed = self.synced.clone();
        self.close_menu(window, cx);
    }

    /// Projects the theme and placeholder onto the editor, once per change (core `TextField`).
    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.initialized {
            self.initialized = true;
            let disabled = self.disabled;
            self.input.update(cx, |input, cx| {
                input.set_auto_grow(MIN_ROWS, MAX_ROWS, cx);
                input.set_disabled(disabled, cx);
            });
            if self.model.is_none() {
                self.model = self.current_model();
            }
        }
        if let Some(value) = self.pending_value.take() {
            self.apply_value(value, window, cx);
        }
        let theme = cx.theme();
        let key = (theme.name, theme.glass);
        if self.styled_for != Some(key) {
            self.styled_for = Some(key);
            let style = InputEditorStyle {
                foreground: theme.color.fg,
                muted_foreground: theme.color.fg_subtle,
                selection: theme.color.selection_text,
                caret: theme.color.fg,
                ..InputEditorStyle::default()
            };
            self.input.update(cx, |input, _| input.set_editor_style(style));
        }
        let placeholder = self.placeholder_text();
        if self.applied_placeholder.as_ref() != Some(&placeholder) {
            self.applied_placeholder = Some(placeholder.clone());
            self.input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        }
    }

    fn placeholder_text(&self) -> SharedString {
        self.placeholder
            .clone()
            .unwrap_or_else(|| format!("Ask {} to change code, explain, or run a task…", self.assistant_name).into())
    }

    fn remove_handle(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.remove_focus.entry(id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    fn render_chips(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.attachments.is_empty() {
            return None;
        }
        let pill = self.variant == ComposerVariant::Pill;
        let disabled = self.disabled;
        let mut chips = Vec::with_capacity(self.attachments.len());
        for attachment in self.attachments.clone() {
            let handle = self.remove_handle(&attachment.id, cx);
            let id = attachment.id.clone();
            let this = cx.entity().downgrade();
            chips.push(
                AttachmentChip::new(attachment)
                    .disabled(disabled)
                    .remove_focus(handle)
                    .on_remove(move |_, window, cx| {
                        let _ = this.update(cx, |composer, cx| composer.remove(&id, window, cx));
                    }),
            );
        }
        Some(div().flex().flex_wrap().gap(sp(6.)).when(pill, |this| this.px(sp(8.))).children(chips).into_any_element())
    }

    fn render_textarea(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let md = theme.text.md;
        let (fg, subtle) = (theme.color.fg, theme.color.fg_subtle);
        let editor = div().flex().flex_1().min_w_0().text_size(px(md.size)).line_height(px(md.line_height)).text_color(fg);
        if self.disabled {
            let (text, color) = if self.value.is_empty() { (self.placeholder_text(), subtle) } else { (self.value.clone(), fg) };
            return editor
                .min_h(px(md.line_height * MIN_ROWS as f32))
                .max_h(px(md.line_height * MAX_ROWS as f32))
                .overflow_hidden()
                .child(Text::new(text).size(TextSize::Md).color(color))
                .into_any_element();
        }
        editor
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_menu_up))
            .on_action(cx.listener(Self::on_menu_down))
            .on_action(cx.listener(Self::on_menu_accept))
            .on_action(cx.listener(Self::on_menu_dismiss))
            .on_action(cx.listener(Self::on_send))
            .child(div().w_full().child(Textarea::new(&self.input)))
            .into_any_element()
    }
}

impl Focusable for PromptComposer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for PromptComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor(window, cx);
        // The caret moved without an edit (arrows, a click): re-detect the trigger after this frame (the overlay host
        // must not be updated while the window renders).
        let key_moved = self.synced.as_ref().is_none_or(|(text, caret)| *text != self.value || *caret != self.caret(cx));
        if key_moved {
            cx.defer_in(window, |composer, window, cx| composer.sync_menu(window, cx));
        }

        let pill = self.variant == ComposerVariant::Pill;
        let disabled = self.disabled;
        let busy = self.busy;
        let focused = !disabled && (self.state == Some(ControlState::Focused) || self.tray_focus.contains_focused(window, cx));
        let ring = focused || busy;
        let can_send = self.can_send();
        let chips = self.render_chips(cx);
        // Pill: the chips sit above the tray; rounded: inside it, above the well.
        let (outer_chips, chips) = if pill { (chips, None) } else { (None, chips) };
        let textarea = self.render_textarea(cx);
        let entity = cx.entity().downgrade();
        let pulse = (busy && !motion::reduced(cx)).then(|| {
            let radius = if pill { 999. } else { cx.theme().radius.tray };
            motion::isolated(
                (self.id.clone(), "hz-composer-pulse"),
                StyleRefinement::default().absolute().inset_0(),
                window,
                cx,
                |_| RingPulse { radius },
                |_| false,
            )
        });
        let busy_label = (busy && !pill).then(|| {
            let sm = cx.theme().text.sm;
            AiLabel::new((self.id.clone(), "hz-composer-working"), format!("{} is working…", self.assistant_name), sm.size, sm.line_height)
                .truncate(true)
                .animated(!motion::reduced(cx))
        });
        let context_meter = self.context_meter.clone().map(|slot| slot(window, cx));

        let attach = {
            let (on_attach, on_mention) = (entity.clone(), entity.clone());
            [
                IconButton::new("hz-composer-attach", IconName::Paperclip)
                    .label("Attach file")
                    .size(Size::Sm)
                    .disabled(disabled)
                    .on_click(move |_: &ClickEvent, window, cx| {
                        let _ = on_attach.update(cx, |composer, cx| composer.attach_files(window, cx));
                    }),
                IconButton::new("hz-composer-mention", IconName::At)
                    .label("Mention file")
                    .size(Size::Sm)
                    .disabled(disabled)
                    .on_click(move |_: &ClickEvent, window, cx| {
                        let _ = on_mention.update(cx, |composer, cx| composer.insert_at(window, cx));
                    }),
            ]
        };
        let send = {
            let action = entity.clone();
            let button = if busy {
                IconButton::new("hz-composer-stop", IconName::Stop).label("Stop").disabled(disabled)
            } else {
                IconButton::new("hz-composer-send", IconName::ArrowUp).label("Send").disabled(!can_send)
            };
            button.variant(ButtonVariant::Ai).size(Size::Sm).on_click(move |_: &ClickEvent, window, cx| {
                let _ = action.update(cx, |composer, cx| if composer.busy { composer.stop(window, cx) } else { composer.submit(window, cx) });
            })
        };
        let picker = (!self.models.is_empty()).then(|| {
            let on_change = entity.clone();
            let mut picker = ModelPicker::new("hz-composer-model")
                .compact(true)
                .models(self.models.clone())
                .disabled(disabled)
                .on_value_change(move |id, window, cx| {
                    let _ = on_change.update(cx, |composer, cx| composer.choose_model(id, window, cx));
                });
            if let Some(model) = self.current_model() {
                picker = picker.value(model);
            }
            picker
        });

        let theme = cx.theme();
        let radius = if pill { 999. } else { theme.radius.tray };
        let tray_fill = theme.depth.tray.face.background().expect("tray face is a vertical gradient");
        // Web `@max-[26rem]:hidden` on the hint: the tray's content width, from its last painted bounds.
        let show_hint = self.tray.bounds().is_none_or(|b| f32::from(b.size.width) - 2. * TRAY_PAD >= HINT_MIN_WIDTH);
        let hint = (!busy && show_hint).then(|| {
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(theme.text.xs.size))
                .line_height(px(theme.text.xs.line_height))
                .text_color(theme.color.fg_subtle)
                .child(web_text("↵ send · ⇧↵ new line"))
        });

        let focus_text = entity.clone();
        let base = div()
            .id("hz-composer-tray")
            .track_focus(&self.tray_focus)
            .flex()
            .w_full()
            .min_w_0()
            .when(!disabled, |this| {
                // A press on the tray (not on a control inside it) focuses the text, before the tray's own focus.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    if window.default_prevented() {
                        return;
                    }
                    window.prevent_default();
                    if let Some(composer) = focus_text.upgrade() {
                        let handle = composer.read(cx).input.read(cx).focus_handle(cx);
                        handle.focus(window, cx);
                    }
                })
            })
            .map(|this| {
                if pill {
                    this.flex_row().items_end().gap(sp(4.)).px(sp(PILL_PAD_X)).py(sp(PILL_PAD_Y))
                } else {
                    this.flex_col().gap(sp(10.)).p(sp(TRAY_PAD))
                }
            });

        let content: Vec<AnyElement> = if pill {
            vec![
                div().flex().flex_none().items_center().children(attach).into_any_element(),
                div().flex().flex_1().min_w_0().self_center().px(sp(4.)).child(textarea).into_any_element(),
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(sp(2.))
                    .children(picker)
                    .children(context_meter)
                    .child(send)
                    .into_any_element(),
            ]
        } else {
            let well = div()
                .flex()
                .rounded(px(theme.radius.card))
                .bg(theme.color.well)
                .shadow(well_shadows(theme))
                .px(sp(12.))
                .py(sp(10.))
                .child(textarea);
            let toolbar = div()
                .flex()
                .items_center()
                .gap(sp(4.))
                .min_w_0()
                .children(attach)
                .children(picker)
                .children(context_meter)
                .child(div().flex().flex_1().min_w_0().justify_end().children(busy_label).children(hint))
                .child(send);
            chips.into_iter().chain([well.into_any_element(), toolbar.into_any_element()]).collect()
        };

        let tray = if ring {
            // Web `hz-ai-ring shadow-hz-ai-glow`: the glow replaces the tray's shadow, the tray gradient stays (also
            // under the 1px transparent border), and the gradient band is the outer 1px of the padding box (the
            // `::before` is `inset-0` inside the border).
            base.relative()
                .rounded(px(radius))
                .bg(tray_fill)
                .shadow(ai_glow(theme))
                .child(div().absolute().inset(px(1.)).children(ai_ring_layers(radius - 1., tray_fill, theme)))
                .children(content)
                .children(pulse)
                .into_any_element()
        } else {
            Surface::on(base, theme.depth.tray.clone(), radius).children(content).children(pulse).into_any_element()
        };

        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .gap(sp(8.))
            .w_full()
            .min_w_0()
            .children(outer_chips)
            .child(div().w_full().when(disabled, |this| this.opacity(DISABLED_OPACITY).cursor_not_allowed()).child(self.tray.track(tray)))
    }
}

/// The busy pulse (web `hz-animate-ring-pulse`): a ring growing outside the tray while it fades. An isolated view:
/// its frames re-render nothing else.
struct RingPulse {
    radius: f32,
}

impl Render for RingPulse {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = cx.theme().color.ai_2;
        let radius = self.radius;
        div().size_full().relative().with_animation(
            "hz-ring-pulse",
            Animation::new(PULSE).repeat().with_easing(ease_out_quint()),
            move |this, t| {
                let spread = (t * PULSE_SPREAD).max(0.01);
                let o = px(-spread);
                this.child(
                    div()
                        .absolute()
                        .top(o)
                        .bottom(o)
                        .left(o)
                        .right(o)
                        .rounded(px(radius + spread))
                        .border(px(spread))
                        .border_color(color.opacity(0.45 * (1. - t))),
                )
            },
        )
    }
}

type ChooseCallback = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The slash / mention listbox in its overlay layer: a tray (`hz-tray rounded-hz-tray p-2 max-h-64`) as wide as the
/// composer's tray, rows with the raised highlight.
struct CompletionMenu {
    items: MenuItems,
    active: usize,
    /// The composer's tray: the menu takes its width (web `w-[var(--radix-popover-trigger-width)]`).
    anchor: Anchor,
    scroll: ScrollHandle,
    on_choose: ChooseCallback,
}

impl CompletionMenu {
    fn set_items(&mut self, items: MenuItems, reset: bool, cx: &mut Context<Self>) {
        let len = items.len();
        if self.items != items {
            self.items = items;
            cx.notify();
        }
        let active = if reset { 0 } else { self.active.min(len.saturating_sub(1)) };
        self.set_active(active, cx);
    }

    fn set_active(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.active != index {
            self.active = index;
            self.scroll.scroll_to_item(index);
            cx.notify();
        }
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.items.len() as isize;
        if n > 0 {
            self.set_active((self.active as isize + delta).rem_euclid(n) as usize, cx);
        }
    }
}

impl Render for CompletionMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fg, muted, subtle) = (theme.color.fg, theme.color.fg_muted, theme.color.fg_subtle);
        let (depth, radius) = (theme.depth.tray.clone(), theme.radius.tray);
        let mono = theme.font.mono.clone();
        let md = theme.text.md;
        let base_text = theme.text.base;
        let width = self.anchor.bounds().map(|b| b.size.width);
        let menu = cx.entity().downgrade();
        let on_choose = self.on_choose.clone();
        let row = |index: usize, id: ElementId, active: usize| {
            let (choose, menu) = (on_choose.clone(), menu.clone());
            ListRow::new(id)
                .highlighted(index == active)
                .on_hover(move |_, cx| {
                    let _ = menu.update(cx, |menu, cx| menu.set_active(index, cx));
                })
                .on_click(move |_, window, cx| choose(index, window, cx))
        };
        let active = self.active;
        let rows: Vec<AnyElement> = match &self.items {
            MenuItems::Slash(items) => items
                .iter()
                .enumerate()
                .map(|(index, command)| {
                    row(index, ElementId::Name(command.name.clone()), active)
                        .child(div().flex().flex_none().child(Icon::new(command.icon.unwrap_or(IconName::Slash)).size(sp(16.)).color(subtle)))
                        .child(
                            div()
                                .flex_none()
                                .font_family(mono.clone())
                                .text_size(px(base_text.size))
                                .line_height(px(base_text.line_height))
                                .child(web_text(format!("/{}", command.name))),
                        )
                        .child(div().min_w_0().child(Text::new(command.description.clone()).size(TextSize::Sm).color(muted).truncate()))
                        .into_any_element()
                })
                .collect(),
            MenuItems::Mention(items) => items
                .iter()
                .enumerate()
                .map(|(index, mention)| {
                    let kind = mention.kind.unwrap_or_else(|| file_kind_from_name(&mention.label));
                    row(index, ElementId::Name(mention.id.clone()), active)
                        .child(FileIcon::new(kind))
                        .child(div().min_w_0().child(Text::new(mention.label.clone()).size(TextSize::Md).truncate()))
                        .children(mention.detail.clone().map(|detail| {
                            div().ml_auto().flex_none().child(Text::new(detail).size(TextSize::Sm).color(subtle))
                        }))
                        .into_any_element()
                })
                .collect(),
        };
        Surface::on(
            div().id("hz-composer-menu").overflow_y_scroll().track_scroll(&self.scroll),
            depth,
            radius,
        )
        .flex()
        .flex_col()
        .when_some(width, |this, width| this.w(width))
        .max_h(px(MENU_MAX_HEIGHT))
        .p(px(cx.theme().inset.tray_pad)) // web: `p-hz-tray-pad`
        // The tray's own type step (rows set theirs; the overlay host only gives the window's base text style).
        .text_size(px(md.size))
        .line_height(px(md.line_height))
        .text_color(fg)
        .children(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_slash_at_line_start() {
        let t = detect("/te", 3).unwrap();
        assert_eq!((t.kind, t.query.as_str(), t.start, t.end), (TriggerKind::Slash, "te", 0, 3));
        let t = detect("hi\n/fix", 7).unwrap();
        assert_eq!((t.kind, t.start), (TriggerKind::Slash, 3));
        assert!(detect("a /te", 5).is_none_or(|t| t.kind != TriggerKind::Slash));
        assert!(detect("/te x", 5).is_none());
    }

    #[test]
    fn detects_mention_after_space() {
        let t = detect("see @Rate", 9).unwrap();
        assert_eq!((t.kind, t.query.as_str(), t.start), (TriggerKind::Mention, "Rate", 4));
        let t = detect("@", 1).unwrap();
        assert_eq!((t.kind, t.query.as_str(), t.start), (TriggerKind::Mention, "", 0));
        assert!(detect("mail@x", 6).is_none());
        // The caret before the query's end completes what is before it.
        let t = detect("@Rate", 3).unwrap();
        assert_eq!(t.query, "Ra");
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(100), "1 KB");
        assert_eq!(format_size(48 * 1024), "48 KB");
        assert_eq!(format_size(3 * 1_048_576 / 2), "1.5 MB");
    }
}
