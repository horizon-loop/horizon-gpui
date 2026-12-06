//! Fields: the sunken [`Well`] every text-like control sits in (web `inputs/well.ts` + `hz-field`, GPUIX
//! `inputs/well.tsx`) and [`TextField`], the reference **stateful component** (an entity wrapping gpui-base's text
//! editing engine; pattern documented in `skills/horizon-gpui/references/infra.md`).
//!
//! Well look (`hz-field relative rounded-hz-field px-3 text-hz-md`):
//! - rest: `bg-hz-well` + `shadow-hz-well` (inset top shade, inset 1px ring; dark adds a 1px lit line below),
//!   painted as native inset box shadows on the well itself, so the ring sits inside the box like CSS;
//! - hover (not focused): `color-mix(well 92%, fg)`;
//! - focused: `bg-hz-surface` and `shadow-hz-focus` (1px focus ring at 60% + 4px glow at 16%, outside the box),
//!   painted as two absolute border layers (a GPUI spread shadow keeps the box radius, CSS grows it);
//! - validation: `ring-2` in danger / warning / success, 2px outside; disabled: `opacity-45`.

use crate::sp;
use super::list::DISABLED_OPACITY;
use crate::color::{BLACK, alpha, mix, parse};
use crate::components::{IconName, Text, TextSize, icon_svg};
use crate::interaction::ControlState;
use crate::theme::{ActiveTheme, Theme, ThemeName};
use gpui::{
    AnyElement, App, AppContext, BoxShadow, ClickEvent, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, Hsla, InteractiveElement, IntoElement, ParentElement, Refineable, Render, RenderOnce, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Subscription, Window, div, point, prelude::FluentBuilder, px,
};
use gpui_base::input::{Input, InputEditorStyle, InputEvent, InputState};
use smallvec::SmallVec;
use std::rc::Rc;

/// Field height (web `ControlSize` on wells: `h-hz-control-sm`, `h-hz-field`, `h-hz-field-lg`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FieldSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl FieldSize {
    pub fn height(self, theme: &Theme) -> f32 {
        match self {
            FieldSize::Sm => theme.space.control_sm,
            FieldSize::Md => theme.space.field,
            FieldSize::Lg => theme.space.field_lg,
        }
    }
}

/// Ring colour of a field (web `Validation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Validation {
    #[default]
    None,
    Error,
    Warning,
    Success,
}

impl Validation {
    fn color(self, theme: &Theme) -> Option<Hsla> {
        match self {
            Validation::None => None,
            Validation::Error => Some(theme.color.danger),
            Validation::Warning => Some(theme.color.warning),
            Validation::Success => Some(theme.color.success),
        }
    }
}

/// `--hz-shadow-well` (tokens.css 136 light, 255 dark) as GPUI shadows, bottom to top: the resting `hz-well` look
/// for plain wells that have no hover or focus look of their own (a prompt composer's body).
pub fn well_shadows(theme: &Theme) -> Vec<BoxShadow> {
    let (shade, blur, shade_a, ring_a) = match theme.name {
        ThemeName::Light => (parse("oklch(23% 0.01 264)").expect("static token"), 3., 0.12, 0.05),
        ThemeName::Dark => (BLACK, 4., 0.6, 0.45),
    };
    let shadow = |color: Hsla, y: f32, blur: f32, spread: f32, inset: bool| BoxShadow {
        color,
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    };
    let mut shadows = Vec::with_capacity(3);
    if theme.name == ThemeName::Dark {
        shadows.push(shadow(alpha(crate::color::WHITE, 0.05).to_hsla(), 1., 0., 0., false));
    }
    shadows.push(shadow(alpha(shade, ring_a).to_hsla(), 0., 0., 1., true));
    shadows.push(shadow(alpha(shade, shade_a).to_hsla(), 1., blur, 0., true));
    shadows
}

/// An absolute layer `outset` px outside the box with a `width` border, corners following the box's.
fn outline(radius: f32, outset: f32, width: f32, color: Hsla) -> gpui::Div {
    let o = px(-outset);
    div().absolute().top(o).bottom(o).left(o).right(o).rounded(px(radius + outset)).border(px(width)).border_color(color)
}

/// The sunken field well: a row (`px-3 gap-2 items-center`) at a field height. Interactive wells need an id (hover
/// lives in element state). `Styled` refinements (padding, gap, width, ...) apply last, over the well's own layout;
/// change the corner radius with [`Well::radius`] so the focus and validation outlines follow it.
#[derive(IntoElement)]
pub struct Well {
    id: ElementId,
    size: FieldSize,
    height: Option<f32>,
    radius: Option<f32>,
    focused: bool,
    state: Option<ControlState>,
    validation: Validation,
    disabled: bool,
    on_press: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 4]>,
}

impl Well {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Well {
            id: id.into(),
            size: FieldSize::Md,
            height: None,
            radius: None,
            focused: false,
            state: None,
            validation: Validation::None,
            disabled: false,
            on_press: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    /// Free height (growing wells: text areas, tag inputs); default the size's field height.
    pub fn height(mut self, height: Option<f32>) -> Self {
        self.height = height;
        self
    }

    /// Corner radius in px (default `theme.radius.field`); the focus glow and validation ring follow it.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// The editor inside holds focus: surface fill and the focus glow.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// Static hover or focused look (mocks, docs).
    pub fn state(mut self, state: Option<ControlState>) -> Self {
        self.state = state;
        self
    }

    pub fn validation(mut self, validation: Validation) -> Self {
        self.validation = validation;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Press on the well's padding or adornments: fields focus their editor here (web `focusField`).
    pub fn on_press(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Well {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Well {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Well {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let radius = self.radius.unwrap_or(theme.radius.field);
        let focused = !self.disabled && (self.focused || self.state == Some(ControlState::Focused));
        let static_hover = !self.disabled && !focused && self.state == Some(ControlState::Hover);
        let well = theme.color.well;
        let hover_fill = mix(theme.oklch.well, theme.oklch.fg, 0.08).to_hsla();
        let ring = theme.color.focus_ring;
        let text = theme.text.md;
        let height = self.height.unwrap_or_else(|| self.size.height(theme));
        let validation = self.validation.color(theme);

        let mut root = div()
            .id(self.id)
            .debug_selector(|| "hz-field-well".into())
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(sp(8.))
            .px(sp(12.))
            .h(px(height))
            .min_w_0()
            .rounded(px(radius))
            .text_color(theme.color.fg)
            .text_size(px(text.size))
            .line_height(px(text.line_height))
            .map(|this| {
                if focused {
                    this.bg(theme.color.surface)
                        .child(outline(radius, 4., 3., ring.opacity(0.16)))
                        .child(outline(radius, 1., 1., ring.opacity(0.6)))
                } else {
                    this.bg(if static_hover { hover_fill } else { well }).shadow(well_shadows(theme))
                }
            })
            .when(!focused && !self.disabled, |this| this.hover(move |style| style.bg(hover_fill)))
            .when_some(validation, |this, color| this.child(outline(radius, 2., 2., color)))
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY).cursor_not_allowed())
            .when(!self.disabled, |this| this.cursor_text())
            .when_some(self.on_press.filter(|_| !self.disabled), |this, handler| {
                this.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| handler(window, cx))
            });
        root.style().refine(&self.style);
        root.children(self.children)
    }
}

/// What a [`TextField`] reports to subscribers (`cx.subscribe`); the same moments as its `on_*` callbacks.
#[derive(Clone, Debug, PartialEq)]
pub enum TextFieldEvent {
    /// The user edited the text (typing, paste, cut, undo, the clear button). Not emitted by
    /// [`TextField::set_value`].
    Change(SharedString),
    /// Enter.
    Submit(SharedString),
    /// The clear button.
    Clear,
}

type Callback = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Slot = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Chrome's width of a bare `<input size=20>` in 14px Inter: the editor's flex basis, so a field in a shrink-wrapping
/// row is as wide as the web's (GPUIX `TextField.tsx`). Stretching parents still widen it.
const INTRINSIC_WIDTH: f32 = 166.;

/// Single-line text input in a sunken well (web `inputs/TextField.tsx`): an entity that owns a gpui-base
/// [`InputState`] (editing, selection, IME, undo, clipboard) and paints the HorizonUI look around it.
///
/// ```ignore
/// let field = cx.new(|cx| {
///     TextField::new("branch", window, cx)
///         .placeholder("Branch name")
///         .default_value("feature/rate-table")
///         .clearable(true)
///         .on_submit(|value, _, _| println!("{value}"))
/// });
/// // render: .child(field.clone())
/// ```
///
/// Uncontrolled by default: the field keeps the text, the owner reads [`TextField::value`] or listens. Controlled:
/// the owner calls [`TextField::set_value`] when its model changes (no change event comes back, so there is no
/// feedback loop) and updates its model from `on_change`.
pub struct TextField {
    id: ElementId,
    input: Entity<InputState>,
    pending_value: Option<SharedString>,
    placeholder: SharedString,
    size: FieldSize,
    state: Option<ControlState>,
    validation: Validation,
    disabled: bool,
    mono: bool,
    clearable: bool,
    leading: Option<IconName>,
    trailing: Option<Slot>,
    empty_trailing: Option<Slot>,
    on_change: Option<Callback>,
    on_submit: Option<Callback>,
    on_clear: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    /// Theme the editor style was projected for.
    styled_for: Option<(ThemeName, bool)>,
    /// Placeholder last handed to the editor.
    applied_placeholder: Option<SharedString>,
    /// The text as last reported (or set): change events that do not change it are dropped (gpui-base reports one
    /// after Enter in a single-line input).
    value: SharedString,
    /// Caller refinements of the well (opt-in; none by default): web `className` on a TextField.
    style: StyleRefinement,
    _subscriptions: [Subscription; 1],
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl TextField {
    pub fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let subscription = cx.subscribe_in(&input, window, Self::on_input_event);
        TextField {
            id: id.into(),
            input,
            pending_value: None,
            placeholder: SharedString::default(),
            size: FieldSize::Md,
            state: None,
            validation: Validation::None,
            disabled: false,
            mono: false,
            clearable: false,
            leading: None,
            trailing: None,
            empty_trailing: None,
            on_change: None,
            on_submit: None,
            on_clear: None,
            styled_for: None,
            applied_placeholder: None,
            value: SharedString::default(),
            style: StyleRefinement::default(),
            _subscriptions: [subscription],
        }
    }

    /// The initial text (uncontrolled). Applied on the first render.
    pub fn default_value(mut self, value: impl Into<SharedString>) -> Self {
        let value = value.into();
        self.value = value.clone();
        self.pending_value = Some(value);
        self
    }

    /// Shown in `fg-subtle` while empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    /// Static hover or focused look (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn validation(mut self, validation: Validation) -> Self {
        self.validation = validation;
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

    /// A clear button while the field has a value.
    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    /// A 16px `fg-subtle` icon before the text.
    pub fn leading(mut self, icon: IconName) -> Self {
        self.leading = Some(icon);
        self
    }

    /// An element after the text (and after the clear button), rebuilt every render.
    pub fn trailing<E: IntoElement>(mut self, build: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.trailing = Some(Rc::new(move |window, cx| build(window, cx).into_any_element()));
        self
    }

    /// Shown instead of nothing while the field is empty (a shortcut hint).
    pub fn empty_trailing<E: IntoElement>(mut self, build: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        self.empty_trailing = Some(Rc::new(move |window, cx| build(window, cx).into_any_element()));
        self
    }

    /// Every user edit, with the whole text.
    pub fn on_change(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(listener));
        self
    }

    /// Enter, with the whole text.
    pub fn on_submit(mut self, listener: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_submit = Some(Rc::new(listener));
        self
    }

    /// The clear button was pressed (after the text was cleared and `on_change("")` ran).
    pub fn on_clear(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(listener));
        self
    }

    /// The current text.
    pub fn value(&self) -> SharedString {
        self.value.clone()
    }

    /// Replaces the text (controlled use). Emits no change event.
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

    /// Moves keyboard focus into the field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if !self.disabled {
            self.input.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// The gpui-base editing state, for what the field does not wrap (selection, cursor, masks).
    pub fn input(&self) -> &Entity<InputState> {
        &self.input
    }

    fn on_input_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::Change => {
                let value = self.input.read(cx).value();
                if value == self.value {
                    return;
                }
                if value.is_empty() != self.value.is_empty() {
                    cx.notify();
                }
                self.value = value.clone();
                if let Some(listener) = self.on_change.clone() {
                    listener(&value, window, cx);
                }
                cx.emit(TextFieldEvent::Change(value));
            }
            InputEvent::PressEnter { .. } => {
                let value = self.input.read(cx).value();
                if let Some(listener) = self.on_submit.clone() {
                    listener(&value, window, cx);
                }
                cx.emit(TextFieldEvent::Submit(value));
            }
            // The well's focused look: the field may sit in a cached view that a focus change does not re-render.
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
        }
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_value("", window, cx);
        if let Some(listener) = self.on_change.clone() {
            listener(&SharedString::default(), window, cx);
        }
        cx.emit(TextFieldEvent::Change(SharedString::default()));
        if let Some(listener) = self.on_clear.clone() {
            listener(window, cx);
        }
        cx.emit(TextFieldEvent::Clear);
        self.focus(window, cx);
    }

    /// Projects the theme onto the editor: placeholder in `fg-subtle` (gpui-base paints it in its own muted colour
    /// otherwise), caret in `fg` (CSS `caret-color: auto`), selection in `selection-text`.
    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(value) = self.pending_value.take() {
            self.input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let theme = cx.theme();
        let key = (theme.name, theme.glass);
        let placeholder = self.placeholder.clone();
        if self.styled_for != Some(key) {
            let style = InputEditorStyle {
                foreground: theme.color.fg,
                muted_foreground: theme.color.fg_subtle,
                selection: theme.color.selection_text,
                caret: theme.color.fg,
                ..InputEditorStyle::default()
            };
            self.styled_for = Some(key);
            self.input.update(cx, |input, _| input.set_editor_style(style));
        }
        if self.applied_placeholder.as_ref() != Some(&placeholder) {
            self.applied_placeholder = Some(placeholder.clone());
            self.input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        }
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

/// Refines the well, applied after its own layout (web `className="px-2.5 text-hz-base"` on a reply field): padding,
/// text size, width. Nothing is refined unless the caller asks.
impl Styled for TextField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_editor(window, cx);
        let theme = cx.theme();
        let subtle = theme.color.fg_subtle;
        let hover = theme.color.hover;
        let fg = theme.color.fg;
        let mono = self.mono.then(|| theme.font.mono.clone());
        let line_height = theme.text.md.line_height;
        let focused = self.is_focused(window, cx);
        let empty = self.value.is_empty();
        let this = cx.entity().downgrade();

        let editor = div()
            .debug_selector(|| "hz-field-editor".into())
            .flex()
            .flex_grow_1()
            .flex_shrink_1()
            .flex_basis(px(INTRINSIC_WIDTH))
            .min_w_0()
            .h(px(line_height))
            .when_some(mono, |this, family| this.font_family(family))
            .map(|this| {
                if self.disabled {
                    // Not focusable and no hitbox: a disabled field shows its text (or placeholder) and nothing else.
                    let value = self.value.clone();
                    let (text, color) = if value.is_empty() { (self.placeholder.clone(), subtle) } else { (value, fg) };
                    this.child(Text::new(text).size(TextSize::Md).color(color).truncate())
                } else {
                    this.child(Input::new(&self.input))
                }
            });

        let press = this.clone();
        let clear = this;
        Well::new(self.id.clone())
            .size(self.size)
            .focused(focused)
            .state(self.state)
            .validation(self.validation)
            .disabled(self.disabled)
            .on_press(move |window, cx| {
                if let Some(field) = press.upgrade() {
                    let focus = field.read(cx).focus_handle(cx);
                    focus.focus(window, cx);
                }
            })
            .when_some(self.leading, |this, icon| {
                this.child(icon_svg(icon, px(16.)).text_color(subtle).debug_selector(|| "hz-field-leading".into()))
            })
            .child(editor)
            .when(self.clearable && !empty && !self.disabled, |this| {
                this.child(
                    div()
                        .id("hz-field-clear")
                        .debug_selector(|| "hz-field-clear".into())
                        .group("hz-field-clear")
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(sp(20.))
                        .rounded_full()
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .on_click(move |_: &ClickEvent, window, cx| {
                            let _ = clear.update(cx, |field, cx| field.clear(window, cx));
                        })
                        .child(
                            icon_svg(IconName::Close, px(12.))
                                .text_color(subtle)
                                .group_hover("hz-field-clear", move |style| style.text_color(fg)),
                        ),
                )
            })
            .when(empty, |this| this.children(self.empty_trailing.as_ref().map(|build| build(window, cx))))
            .children(self.trailing.as_ref().map(|build| build(window, cx)))
            .map(|mut well| {
                well.style().refine(&self.style);
                well
            })
    }
}
