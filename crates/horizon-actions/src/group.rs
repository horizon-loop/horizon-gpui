//! `ButtonGroup` and `SplitButton` (web `actions/ButtonGroup.tsx`, `actions/SplitButton.tsx`; GPUIX ports).
//!
//! - `ButtonGroup`: `inline-flex items-center`, `gap-2`; `attached` joins the buttons into one bar: neighbours
//!   overlap by 1px (web `-ml-px`) so their rings share one hairline, inner corners squared (`rounded-l-none` /
//!   `rounded-r-none`).
//! - `SplitButton`: a main [`Button`] and a square chevron button (control height, `px-0`) joined by a 1px divider (primary:
//!   `on-ink` at 30%; secondary: the groove line). The chevron opens a menu of related
//!   actions (web `DropdownMenu align="end"`) on the core menu host: keyboard opens it with the first row
//!   highlighted; a second press on the chevron closes it. Each half keeps its own hover and press look; the inner
//!   corners are square.

use horizon_core::sp;
use crate::toggle_button::ToggleButton;
use gpui::{
    AnyElement, App, ClickEvent, Corners, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    StatefulInteractiveElement,
    SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::components::{Button, ButtonVariant, IconName};
use horizon_core::infra::anchor::{Align, Anchor, Placement};
use horizon_core::infra::menu::{MenuItem, MenuOptions, open_menu};
use horizon_core::infra::overlay::{self, OverlayId};
use horizon_core::interaction::ControlState;
use horizon_core::{ActiveTheme, Size};
use std::rc::Rc;

/// A button in a [`ButtonGroup`].
pub enum GroupButton {
    Button(Button),
    Toggle(ToggleButton),
}

impl From<Button> for GroupButton {
    fn from(button: Button) -> Self {
        GroupButton::Button(button)
    }
}

impl From<ToggleButton> for GroupButton {
    fn from(button: ToggleButton) -> Self {
        GroupButton::Toggle(button)
    }
}

impl GroupButton {
    /// Squares the corners that face a neighbour.
    fn corners(self, corners: Corners<bool>) -> Self {
        match self {
            GroupButton::Button(button) => GroupButton::Button(button.corners(corners)),
            GroupButton::Toggle(button) => GroupButton::Toggle(button.corners(corners)),
        }
    }

    fn size(self, size: Size) -> Self {
        match self {
            GroupButton::Button(button) => GroupButton::Button(button.size(size)),
            GroupButton::Toggle(button) => GroupButton::Toggle(button.size(size)),
        }
    }

    /// Neighbours share one hairline (web `-ml-px`): every button but the last is 1px narrower, taken from its start
    /// padding, so the next one's ring covers its last pixel. The label stays centred between its two hairlines
    /// (`pad − 1` on each side, padding.md P6); trimming the end padding as the web's overlap does leaves it 1px off.
    /// Not a negative margin: GPUI's min-content sizing collapses a row whose children carry negative margins (the
    /// group shrinks to its first button inside a wrapping row).
    fn trim_start(self, size: Size) -> Self {
        let pad = px(button_pad(size) - 1.);
        match self {
            GroupButton::Button(button) => GroupButton::Button(button.pl(pad)),
            GroupButton::Toggle(button) => GroupButton::Toggle(button.pl(pad)),
        }
    }

    fn into_any_element(self) -> AnyElement {
        match self {
            GroupButton::Button(button) => button.into_any_element(),
            GroupButton::Toggle(button) => button.into_any_element(),
        }
    }
}

/// Which corners keep their radius: the outer ones of the first / last button.
fn outer_corners(first: bool, last: bool) -> Corners<bool> {
    Corners { top_left: first, bottom_left: first, top_right: last, bottom_right: last }
}

/// The end padding of a labelled button (web Button `px-3 / px-3.5 / px-[18px]`).
fn button_pad(size: Size) -> f32 {
    match size {
        Size::Sm => 12.,
        Size::Md => 14.,
        Size::Lg => 18.,
    }
}

#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    attached: bool,
    size: Size,
    aria_label: Option<SharedString>,
    buttons: Vec<GroupButton>,
}

impl ButtonGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        ButtonGroup { id: id.into(), attached: false, size: Size::Md, aria_label: None, buttons: Vec::new() }
    }

    /// One segmented bar: shared hairline, inner corners squared.
    pub fn attached(mut self, attached: bool) -> Self {
        self.attached = attached;
        self
    }

    /// Every button's size (default `Md`; it replaces the buttons' own). Web groups size each button; one size per
    /// group keeps the attached seams exact (each trim follows the button padding of the size).
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// A [`Button`] or [`ToggleButton`].
    pub fn child(mut self, button: impl Into<GroupButton>) -> Self {
        self.buttons.push(button.into());
        self
    }

    pub fn children<B: Into<GroupButton>>(mut self, buttons: impl IntoIterator<Item = B>) -> Self {
        self.buttons.extend(buttons.into_iter().map(Into::into));
        self
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let ButtonGroup { id, attached, size, aria_label, buttons } = self;
        let last = buttons.len().saturating_sub(1);
        let children = buttons.into_iter().enumerate().map(|(at, button)| {
            let button = button.size(size);
            let button = if attached { button.corners(outer_corners(at == 0, at == last)) } else { button };
            let button = if attached && at < last { button.trim_start(size) } else { button };
            button.into_any_element()
        });
        div()
            .id(id)
            .debug_selector(|| "hz-button-group".into())
            .flex()
            .flex_none()
            .items_center()
            .when(!attached, |this| this.gap(sp(8.)))
            .when_some(aria_label, |this, label| this.aria_label(label))
            .children(children)
    }
}

/// SplitButton look (web `primary | secondary`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SplitVariant {
    #[default]
    Primary,
    Secondary,
}

type Select = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// A row of a [`SplitButton`] menu.
#[derive(Clone)]
pub struct SplitMenuItem {
    label: SharedString,
    shortcut: Option<SharedString>,
    on_select: Option<Select>,
}

impl SplitMenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        SplitMenuItem { label: label.into(), shortcut: None, on_select: None }
    }

    /// Shown muted on the right, e.g. `"⌘R"`.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn on_select(mut self, listener: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(listener));
        self
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct SplitButton {
    id: ElementId,
    label: SharedString,
    variant: SplitVariant,
    size: Size,
    state: Option<ControlState>,
    disabled: bool,
    on_click: Option<ClickHandler>,
    menu: Rc<[SplitMenuItem]>,
}

impl SplitButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        SplitButton {
            id: id.into(),
            label: label.into(),
            variant: SplitVariant::Primary,
            size: Size::Md,
            state: None,
            disabled: false,
            on_click: None,
            menu: Rc::from([]),
        }
    }

    pub fn variant(mut self, variant: SplitVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Static look of the main half (mocks, docs).
    pub fn state(mut self, state: ControlState) -> Self {
        self.state = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The main action.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// The chevron's menu.
    pub fn menu(mut self, items: impl IntoIterator<Item = SplitMenuItem>) -> Self {
        self.menu = items.into_iter().collect();
        self
    }
}

/// The open menu, kept in keyed element state: `Some` exactly while it is open (its `on_close` clears it).
#[derive(Default)]
struct MenuState {
    open: Option<OverlayId>,
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let SplitButton { id, label, variant, size, state, disabled, on_click, menu } = self;
        let anchor = Anchor::keyed(ElementId::from((id.clone(), "hz-split-anchor")), window, cx);
        let menu_state = window.use_keyed_state(ElementId::from((id.clone(), "hz-split-menu")), cx, |_, _| MenuState::default());
        let theme = cx.theme();
        let button_variant = match variant {
            SplitVariant::Primary => ButtonVariant::Primary,
            SplitVariant::Secondary => ButtonVariant::Secondary,
        };
        let divider = match variant {
            SplitVariant::Primary => div().w(px(1.)).flex_none().bg(theme.color.on_ink.opacity(0.3)),
            SplitVariant::Secondary => div().w(px(1.)).flex_none().bg(theme.depth.groove),
        }
        .debug_selector(|| "hz-split-divider".into());

        let mut main = Button::new(ElementId::from((id.clone(), "main")), label)
            .variant(button_variant)
            .size(size)
            .disabled(disabled)
            .corners(outer_corners(true, false));
        if let Some(state) = state {
            main = main.state(state);
        }
        if let Some(handler) = on_click {
            main = main.on_click(handler);
        }

        let toggle = {
            let anchor = anchor.clone();
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(open) = menu_state.read(cx).open.filter(|&open| overlay::is_open(open, window, cx)) {
                    overlay::close(open, window, cx);
                    return;
                }
                let items: Vec<MenuItem> = menu
                    .iter()
                    .enumerate()
                    .map(|(at, item)| {
                        let row = MenuItem::action(SharedString::from(format!("item-{at}")), item.label.clone());
                        let row = match &item.shortcut {
                            Some(shortcut) => row.shortcut(shortcut.clone()),
                            None => row,
                        };
                        match &item.on_select {
                            Some(listener) => {
                                let listener = listener.clone();
                                row.on_select(move |window, cx| listener(window, cx))
                            }
                            None => row,
                        }
                    })
                    .collect();
                let closed = menu_state.downgrade();
                let options = MenuOptions {
                    placement: Placement { align: Align::End, ..Placement::default() },
                    highlight_first: event.is_keyboard(),
                    keep_open_on: Some(anchor.clone()),
                    on_close: Some(Rc::new(move |_, _, cx| {
                        let _ = closed.update(cx, |state, _| state.open = None);
                    })),
                };
                let opened = open_menu(anchor.clone(), items, options, window, cx).map(|(id, _)| id);
                menu_state.update(cx, |state, _| state.open = opened);
            }
        };
        let chevron = Button::new(ElementId::from((id.clone(), "chevron")), "")
            .variant(button_variant)
            .size(size)
            .disabled(disabled)
            .leading(IconName::ChevronDown)
            .aria_label("More options")
            .corners(outer_corners(false, true))
            .gap(sp(0.))
            // Square (P6: icon-only controls are square): GPUI caps a corner at half the box's shorter side, so a
            // 24px-wide chevron could only round its pill end to 12 on a 30px button.
            .w(px(size.control_height(cx.theme())))
            .px(sp(0.))
            .on_click(toggle);

        div()
            .id(id)
            .debug_selector(|| "hz-split-button".into())
            .flex()
            .flex_none()
            .items_stretch()
            .child(main)
            .child(divider)
            .child(anchor.track(chevron))
    }
}
