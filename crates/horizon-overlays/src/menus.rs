//! `DropdownMenu` and `ContextMenu` (web `overlays/DropdownMenu.tsx`, `overlays/ContextMenu.tsx`, both on
//! `overlays/Menu.tsx`): the core tray menu ([`open_menu`], [`MenuItem`]) opened from a trigger or at the pointer.
//! Keyboard, submenus, typeahead, the gliding highlight and focus return all come from core's `MenuPanel`.

use horizon_core::sp;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use horizon_core::infra::anchor::{Align, Anchor, Placement, Side};
use horizon_core::infra::menu::{MenuItem, MenuOptions, open_menu};
use horizon_core::infra::overlay::{self, OverlayId};
use horizon_core::prelude::*;
use std::rc::Rc;

type OpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The web `DEFAULT_MENU_ITEMS`: neutral file actions with a submenu, a checkbox and a danger item.
pub fn default_menu_items() -> Vec<MenuItem> {
    vec![
        MenuItem::action("copy-path", "Copy path").icon(IconName::Copy).shortcut("⌘⇧C"),
        MenuItem::action("copy-link", "Copy link").icon(IconName::Link),
        MenuItem::action("open-window", "Open in new window").icon(IconName::ExternalLink),
        MenuItem::submenu(
            "edit",
            "Edit",
            vec![
                MenuItem::action("rename", "Rename").shortcut("F2"),
                MenuItem::action("duplicate", "Duplicate").shortcut("⌘D"),
                MenuItem::action("move", "Move to…"),
            ],
        )
        .icon(IconName::Edit),
        MenuItem::separator("sep-1"),
        MenuItem::checkbox("wrap", "Wrap lines", true),
        MenuItem::separator("sep-2"),
        MenuItem::action("delete", "Delete").icon(IconName::Trash).danger(true),
    ]
}

#[derive(Default)]
struct MenuState {
    overlay: Option<OverlayId>,
    initialized: bool,
}

/// Opens and closes one dropdown menu; handed to [`DropdownMenu::trigger_with`] so the control's own activation
/// (click, Enter, Space) toggles it. Opened from the keyboard, the first row starts highlighted.
#[derive(Clone)]
pub struct MenuToggle {
    state: Entity<MenuState>,
    anchor: Anchor,
    items: Rc<[MenuItem]>,
    placement: Placement,
    on_open_change: Option<OpenChange>,
}

impl MenuToggle {
    pub fn is_open(&self, window: &Window, cx: &App) -> bool {
        self.state.read(cx).overlay.is_some_and(|id| overlay::is_open(id, window, cx))
    }

    /// Toggles; `keyboard` (the activating click came from Enter/Space: `event.is_keyboard()`) highlights the first
    /// row.
    pub fn toggle(&self, keyboard: bool, window: &mut Window, cx: &mut App) {
        if self.is_open(window, cx) {
            self.close(window, cx);
        } else {
            self.open(keyboard, window, cx);
        }
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(id) = self.state.read(cx).overlay {
            overlay::close(id, window, cx);
        }
    }

    pub fn open(&self, keyboard: bool, window: &mut Window, cx: &mut App) {
        if self.is_open(window, cx) {
            return;
        }
        let state = self.state.downgrade();
        let on_open_change = self.on_open_change.clone();
        let options = MenuOptions {
            placement: self.placement,
            highlight_first: keyboard,
            keep_open_on: Some(self.anchor.clone()),
            on_close: Some(Rc::new(move |_, window, cx| {
                let _ = state.update(cx, |state, cx| {
                    state.overlay = None;
                    cx.notify();
                });
                if let Some(listener) = &on_open_change {
                    listener(false, window, cx);
                }
            })),
        };
        let opened = open_menu(self.anchor.clone(), self.items.clone(), options, window, cx).map(|(id, _)| id);
        self.state.update(cx, |state, cx| {
            state.overlay = opened;
            cx.notify();
        });
        if opened.is_some()
            && let Some(listener) = &self.on_open_change
        {
            listener(true, window, cx);
        }
    }
}

enum Trigger {
    Element(AnyElement),
    With(Box<dyn FnOnce(MenuToggle) -> AnyElement>),
}

/// Tactile tray menu opened from a trigger (see the module docs). Without a trigger it shows the web default: a
/// ghost "More actions" icon button with a tooltip.
///
/// ```ignore
/// DropdownMenu::new("file-menu", items)
///     .trigger_with(|menu| {
///         Button::new("sort", "Due date").on_click(move |event, w, cx| menu.toggle(event.is_keyboard(), w, cx))
///     })
/// ```
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    items: Rc<[MenuItem]>,
    trigger: Option<Trigger>,
    placement: Placement,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>, items: impl Into<Rc<[MenuItem]>>) -> Self {
        DropdownMenu {
            id: id.into(),
            items: items.into(),
            trigger: None,
            placement: Placement::default(),
            open: None,
            default_open: false,
            on_open_change: None,
        }
    }

    /// A trigger toggled by a click on it (pointer only; use [`DropdownMenu::trigger_with`] for controls).
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(Trigger::Element(trigger.into_any_element()));
        self
    }

    /// A trigger built around the toggle, wired to the control's own activation.
    pub fn trigger_with<E: IntoElement>(mut self, build: impl FnOnce(MenuToggle) -> E + 'static) -> Self {
        self.trigger = Some(Trigger::With(Box::new(move |toggle| build(toggle).into_any_element())));
        self
    }

    pub fn side(mut self, side: Side) -> Self {
        self.placement.side = side;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.placement.align = align;
        self
    }

    /// Controlled open state; pair with [`DropdownMenu::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let anchor = Anchor::keyed((self.id.clone(), "hz-dropdown-anchor"), window, cx);
        let state = window.use_keyed_state((self.id.clone(), "hz-dropdown"), cx, |_, _| MenuState::default());
        let toggle = MenuToggle {
            state: state.clone(),
            anchor: anchor.clone(),
            items: self.items,
            placement: self.placement,
            on_open_change: self.on_open_change,
        };

        let first = !state.read(cx).initialized;
        let wanted = self.open.or((first && self.default_open).then_some(true));
        if first {
            state.update(cx, |state, _| state.initialized = true);
        }
        let is_open = state.read(cx).overlay.is_some();
        if let Some(open) = wanted.filter(|&open| open != is_open) {
            let toggle = toggle.clone();
            window.defer(cx, move |window, cx| {
                if open {
                    toggle.open(false, window, cx);
                } else {
                    toggle.close(window, cx);
                }
            });
        }

        let trigger = match self.trigger {
            Some(Trigger::Element(element)) => {
                let toggle = toggle.clone();
                div()
                    .id(self.id.clone())
                    .flex()
                    .flex_none()
                    .on_click(move |_, window, cx| toggle.toggle(false, window, cx))
                    .child(element)
                    .into_any_element()
            }
            Some(Trigger::With(build)) => build(toggle),
            None => {
                // Web: the tooltip never shows while the menu is open (it would draw under the menu).
                let open = is_open;
                let button = IconButton::new((self.id.clone(), "hz-dropdown-trigger"), IconName::MoreVertical)
                    .label("More actions")
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |event, window, cx| toggle.toggle(event.is_keyboard(), window, cx));
                Tooltip::new((self.id.clone(), "hz-dropdown-tip"), "More actions")
                    .side(Side::Top)
                    .when(open, |this| this.open(false))
                    .child(button)
                    .into_any_element()
            }
        };
        anchor.track(div().flex().flex_none().child(trigger))
    }
}

/// The same tray menu as [`DropdownMenu`], opened at the pointer by a right-click on its target. Without children it
/// shows the web default target: a dashed "Right-click here" box.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    items: Rc<[MenuItem]>,
    target: Option<AnyElement>,
    on_open_change: Option<OpenChange>,
}

impl ContextMenu {
    pub fn new(id: impl Into<ElementId>, items: impl Into<Rc<[MenuItem]>>) -> Self {
        ContextMenu { id: id.into(), items: items.into(), target: None, on_open_change: None }
    }

    /// The area that opens the menu on right-click.
    pub fn child(mut self, target: impl IntoElement) -> Self {
        self.target = Some(target.into_any_element());
        self
    }

    /// Runs when the menu opens or closes (no controlled `open`, like Radix context menus).
    pub fn on_open_change(mut self, listener: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(listener));
        self
    }

    /// Opens `items` at a window point (what a right-click on the target does): stories, programmatic menus.
    pub fn open_at(
        position: gpui::Point<gpui::Pixels>,
        items: impl Into<Rc<[MenuItem]>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<OverlayId> {
        open_menu(position, items, MenuOptions::default(), window, cx).map(|(id, _)| id)
    }
}

/// The web default target: `h-24 w-72 rounded-hz-card border border-dashed border-hz-line-strong text-hz-sm
/// text-hz-fg-muted`, centred label.
pub fn context_menu_target(id: impl Into<ElementId>, label: &'static str, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(sp(288.))
        .h(sp(96.))
        .rounded(px(theme.radius.card))
        .border_1()
        .border_dashed()
        .border_color(theme.color.line_strong)
        .child(Text::new(label).size(TextSize::Sm).color(theme.color.fg_muted))
}

impl RenderOnce for ContextMenu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let items = self.items;
        let on_open_change = self.on_open_change;
        let target = match self.target {
            Some(target) => target,
            None => context_menu_target((self.id.clone(), "hz-context-target"), "Right-click here", cx).into_any_element(),
        };
        div().id(self.id).flex().flex_none().child(target).on_mouse_down(MouseButton::Right, move |event, window, cx| {
            let listener = on_open_change.clone();
            let options = MenuOptions {
                on_close: listener.clone().map(|listener| -> Rc<dyn Fn(_, &mut Window, &mut App)> {
                    Rc::new(move |_, window, cx| listener(false, window, cx))
                }),
                ..MenuOptions::default()
            };
            if open_menu(event.position, items.clone(), options, window, cx).is_some()
                && let Some(listener) = &listener
            {
                listener(true, window, cx);
            }
            cx.stop_propagation();
        })
    }
}
