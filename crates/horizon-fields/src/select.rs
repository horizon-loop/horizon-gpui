//! `Select`: single choice from a list (web `inputs/Select.tsx` on Radix Select, GPUIX `inputs/Select.tsx`). The
//! trigger is a well like TextField; the list opens in a tray below it on the core overlay host and takes focus
//! (arrows, Home/End, Enter/Space, typeahead, Tab and Escape close it; focus returns to the trigger).

use horizon_core::sp;
use crate::option_list::{OptionList, RowStyle, SelectOption, group_options};
use gpui::{
    App, AppContext, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity,
    Window, div, prelude::FluentBuilder,
};
use horizon_core::ActiveTheme;
use horizon_core::components::{Icon, IconName, Text, TextSize};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::field::{FieldSize, Validation, Well};
use horizon_core::infra::overlay::{self, Overlay, OverlayId};
use horizon_core::interaction::ControlState;
use std::rc::Rc;

/// What a [`Select`] reports to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum SelectEvent {
    /// The user chose another option. Not emitted by [`Select::set_value`].
    Change(SharedString),
    /// The list opened (`true`) or closed (`false`), for any reason.
    OpenChange(bool),
}

type Callback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OpenCallback = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Radix `position="popper" sideOffset={6}`, start-aligned, 8px collision padding.
const PLACEMENT: Placement = Placement { side: Side::Bottom, align: Align::Start, offset: 6., align_offset: 0., margin: 8. };

/// Single choice from a list. An entity, created once:
///
/// ```ignore
/// let select = cx.new(|cx| {
///     Select::new("runtime", cx)
///         .options([SelectOption::new("runtime-21", "Runtime 21").description("LTS")])
///         .default_value("runtime-21")
///         .on_change(|value, _, _| println!("{value}"))
/// });
/// ```
///
/// Uncontrolled by default; controlled owners call [`Select::set_value`] (no event back) from their model.
pub struct Select {
    id: ElementId,
    options: Vec<SelectOption>,
    value: Option<SharedString>,
    placeholder: SharedString,
    size: FieldSize,
    disabled: bool,
    validation: Validation,
    state: Option<ControlState>,
    default_open: bool,
    initialized: bool,
    open: Option<OverlayId>,
    anchor: Anchor,
    focus: FocusHandle,
    list: Option<Entity<OptionList>>,
    on_change: Option<Callback>,
    on_open_change: Option<OpenCallback>,
}

impl EventEmitter<SelectEvent> for Select {}

impl Select {
    pub fn new(id: impl Into<ElementId>, cx: &mut Context<Self>) -> Self {
        crate::keys::ensure(cx);
        Select {
            id: id.into(),
            options: Vec::new(),
            value: None,
            placeholder: SharedString::default(),
            size: FieldSize::Md,
            disabled: false,
            validation: Validation::None,
            state: None,
            default_open: false,
            initialized: false,
            open: None,
            anchor: Anchor::new(),
            focus: cx.focus_handle().tab_stop(true),
            list: None,
            on_change: None,
            on_open_change: None,
        }
    }

    pub fn options(mut self, options: impl IntoIterator<Item = SelectOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// The initially chosen value (uncontrolled). Empty or unknown shows the placeholder.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value = (!value.is_empty()).then_some(value);
        self
    }

    /// Shown in `fg-subtle` while nothing is chosen.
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

    /// Opens the list after the first frame (docs, screenshots).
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

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The highlighted row while open (display order: ungrouped options first).
    pub fn highlighted(&self, cx: &App) -> Option<SharedString> {
        let list = self.list.as_ref()?.read(cx);
        list.highlight().and_then(|index| group_options(&self.options).0.get(index).map(|o| o.value.clone()))
    }

    /// Replaces the chosen value (controlled use). Emits nothing.
    pub fn set_value(&mut self, value: Option<SharedString>, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            if let Some(list) = &self.list {
                let checked = self.value.clone();
                list.update(cx, |list, cx| list.set_checked(checked, cx));
            }
            cx.notify();
        }
    }

    pub fn set_options(&mut self, options: Vec<SelectOption>, cx: &mut Context<Self>) {
        self.options = options;
        if let Some(list) = &self.list {
            let (rows, labels) = group_options(&self.options);
            list.update(cx, |list, cx| list.set_rows(rows, labels, cx));
        }
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled != disabled {
            self.disabled = disabled;
            if disabled {
                self.set_open(false, window, cx);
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

    /// Opens or closes the list (after the current update; the trigger needs painted bounds first).
    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        window.defer(cx, move |window, cx| set_open(&this, open, window, cx));
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if !self.disabled {
            self.focus.focus(window, cx);
        }
    }

    fn selected(&self) -> Option<&SelectOption> {
        let value = self.value.as_ref()?;
        self.options.iter().find(|o| &o.value == value)
    }

    /// Builds the list and opens its layer. Highlight starts on the chosen option (Radix focuses it), else the first
    /// enabled one.
    fn open_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled || self.open.is_some() {
            return;
        }
        let this = cx.entity().downgrade();
        let (rows, labels) = group_options(&self.options);
        let start = rows
            .iter()
            .position(|o| Some(&o.value) == self.value.as_ref() && !o.disabled)
            .or_else(|| horizon_core::infra::list::first_enabled(rows.len(), |i| rows[i].disabled));
        let checked = self.value.clone();
        let choose = this.clone();
        let dismiss = this.clone();
        let list = cx.new(|cx| {
            let mut list = OptionList::new((self.id.clone(), "hz-select-list"), RowStyle::Select, self.anchor.clone(), move |index, window, cx| {
                choose_index(&choose, index, window, cx)
            })
            .focusable(cx, move |window, cx| set_open(&dismiss, false, window, cx));
            list.set_rows(rows, labels, cx);
            list.set_checked(checked, cx);
            list.set_highlight(start, cx);
            list
        });
        let focus = list.read(cx).focus_handle(cx);
        let closed = this.clone();
        let layer = Overlay::anchored(&self.anchor, list.clone())
            .placement(PLACEMENT)
            .keep_open_on(&self.anchor)
            .focus(&focus)
            .on_close(move |_, window, cx| {
                // Deferred: `close` may run inside this entity's update (a toggle, a choice).
                let closed = closed.clone();
                window.defer(cx, move |window, cx| {
                    let _ = closed.update(cx, |select, cx| select.on_list_closed(window, cx));
                });
            });
        self.open = overlay::open(layer, window, cx);
        self.list = Some(list);
        cx.notify();
        if let Some(listener) = self.on_open_change.clone() {
            listener(true, window, cx);
        }
        cx.emit(SelectEvent::OpenChange(true));
    }

    fn on_list_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some_and(|id| !overlay::is_open(id, window, cx)) {
            self.open = None;
            self.list = None;
            cx.notify();
            if let Some(listener) = self.on_open_change.clone() {
                listener(false, window, cx);
            }
            cx.emit(SelectEvent::OpenChange(false));
        }
    }

    fn commit(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> Option<OverlayId> {
        let rows = group_options(&self.options).0;
        let option = rows.get(index).filter(|o| !o.disabled)?;
        if self.value.as_ref() != Some(&option.value) {
            let value = option.value.clone();
            self.value = Some(value.clone());
            cx.notify();
            if let Some(listener) = self.on_change.clone() {
                listener(&value, window, cx);
            }
            cx.emit(SelectEvent::Change(value));
        }
        self.open
    }

    fn on_trigger_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if (key == "down" || key == "up") && !event.keystroke.modifiers.modified() {
            self.open_list(window, cx);
            cx.stop_propagation();
        }
    }
}

/// The list chose row `index`: commit it, then close the list (outside the select's update: closing restores focus
/// and runs `on_close`).
fn choose_index(this: &WeakEntity<Select>, index: usize, window: &mut Window, cx: &mut App) {
    if let Ok(Some(id)) = this.update(cx, |select, cx| select.commit(index, window, cx)) {
        overlay::close(id, window, cx);
    }
}

fn set_open(this: &WeakEntity<Select>, open: bool, window: &mut Window, cx: &mut App) {
    let Some(select) = this.upgrade() else { return };
    let current = select.read(cx).open;
    match (open, current) {
        (false, Some(id)) => overlay::close(id, window, cx),
        (true, None) => select.update(cx, |select, cx| select.open_list(window, cx)),
        _ => {}
    }
}

impl Focusable for Select {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Select {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.initialized {
            self.initialized = true;
            if self.default_open {
                let this = cx.entity().downgrade();
                window.defer(cx, move |window, cx| set_open(&this, true, window, cx));
            }
        }
        let focused = self.focus.is_focused(window);
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let fg = theme.color.fg;
        let (text, color) = match self.selected() {
            Some(option) => (option.label.clone(), fg),
            None => (self.placeholder.clone(), subtle),
        };
        let disabled = self.disabled;
        let this = cx.entity().downgrade();

        let hit = div()
            .id("hz-select-trigger")
            .debug_selector(|| "hz-select-trigger".into())
            .absolute()
            .inset_0()
            .when(!disabled, |this_div| {
                this_div
                    .track_focus(&self.focus)
                    .cursor_default()
                    .on_click(move |_: &ClickEvent, window, cx| {
                        let open = this.upgrade().is_some_and(|select| select.read(cx).open.is_some());
                        set_open(&this, !open, window, cx);
                    })
                    .on_key_down(cx.listener(Self::on_trigger_key))
            });

        self.anchor.track(
            Well::new(self.id.clone())
                .size(self.size)
                .focused(focused)
                .state(self.state)
                .validation(self.validation)
                .disabled(disabled)
                .child(div().flex_1().min_w_0().child(Text::new(text).size(TextSize::Md).color(color).truncate()))
                .child(
                    div()
                        .flex_none()
                        // The web's `data-[state=open]:rotate-180` never applies (Radix puts the state on the
                        // trigger, not the icon), so the chevron stays down while open.
                        .child(Icon::new(IconName::ChevronDown).size(sp(16.)).color(subtle)),
                )
                .child(hit),
        )
    }
}
