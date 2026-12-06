//! `DockBar` (web `shell/DockBar.tsx`; GPUIX `shell/DockBar.tsx`): the slim tool-window launcher on the canvas.
//!
//! Web: `nav flex w-11 shrink-0 flex-col py-1`, a vertical toolbar `flex-1 flex-col items-center gap-1`: the top items, a
//! spacer, the bottom items. Buttons `relative grid size-8 place-items-center rounded-hz-field text-hz-fg-muted
//! hover:bg-hz-hover hover:text-hz-fg`, 16px icons; pressed `bg-hz-key-down shadow-hz-key-down text-hz-fg` (no hover
//! change); disabled 45%. A badge is a 14px `Counter` at `-top-0.5 -right-0.5`. Each button has a tooltip on the side
//! facing away from the bar's edge.
//!
//! One tab stop (the pressed item, else the first enabled one); Up/Down move focus (clamped), Home/End jump; Enter or
//! Space presses. Value flow: `active` + `on_active_change` (one open tool window, `None` = none; clicking the open one
//! closes it), uncontrolled from `default_active` in keyed state; or `pressed` (several open at once, controlled) with
//! clicks reported through `on_press(id, next)`.

use horizon_core::sp;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Refineable, RenderOnce, SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, prelude::*,
    px,
};
use horizon_core::components::text::exact_line_with;
use horizon_core::components::{Icon, IconName};
use horizon_core::infra::anchor::Side;
use horizon_core::infra::tooltip::Tooltip;
use horizon_core::{ActiveTheme, Surface, interaction};
use std::collections::HashMap;
use std::rc::Rc;

/// One stripe button (web `StripeItem`).
#[derive(Clone, Debug, PartialEq)]
pub struct StripeItem {
    pub id: SharedString,
    pub label: SharedString,
    pub icon: IconName,
    pub badge: Option<u64>,
    pub disabled: bool,
}

impl StripeItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, icon: IconName) -> Self {
        StripeItem { id: id.into(), label: label.into(), icon, badge: None, disabled: false }
    }

    pub fn badge(mut self, badge: u64) -> Self {
        self.badge = Some(badge);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Which window edge the bar sits on (its tooltips open the other way).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DockSide {
    #[default]
    Left,
    Right,
}

type ActiveChange = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App) + 'static>;
type PressHandler = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct DockBar {
    id: ElementId,
    side: DockSide,
    top: Vec<StripeItem>,
    bottom: Vec<StripeItem>,
    active: Option<Option<SharedString>>,
    default_active: Option<SharedString>,
    on_active_change: Option<ActiveChange>,
    pressed: Option<Vec<SharedString>>,
    on_press: Option<PressHandler>,
    focus_handles: HashMap<SharedString, FocusHandle>,
    style: StyleRefinement,
}

impl DockBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        DockBar {
            id: id.into(),
            side: DockSide::Left,
            top: Vec::new(),
            bottom: Vec::new(),
            active: None,
            default_active: None,
            on_active_change: None,
            pressed: None,
            on_press: None,
            focus_handles: HashMap::new(),
            style: StyleRefinement::default(),
        }
    }

    pub fn side(mut self, side: DockSide) -> Self {
        self.side = side;
        self
    }

    pub fn top(mut self, items: impl IntoIterator<Item = StripeItem>) -> Self {
        self.top = items.into_iter().collect();
        self
    }

    pub fn bottom(mut self, items: impl IntoIterator<Item = StripeItem>) -> Self {
        self.bottom = items.into_iter().collect();
        self
    }

    /// Controlled open tool window (`None`: none).
    pub fn active(mut self, active: Option<SharedString>) -> Self {
        self.active = Some(active);
        self
    }

    /// Uncontrolled start.
    pub fn default_active(mut self, active: impl Into<SharedString>) -> Self {
        self.default_active = Some(active.into());
        self
    }

    pub fn on_active_change(mut self, f: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static) -> Self {
        self.on_active_change = Some(Rc::new(f));
        self
    }

    /// Several tool windows open at once, controlled: the pressed ids. `active` is ignored; clicks go to `on_press`.
    pub fn pressed<S: Into<SharedString>>(mut self, pressed: impl IntoIterator<Item = S>) -> Self {
        self.pressed = Some(pressed.into_iter().map(Into::into).collect());
        self
    }

    /// A click on an item: `next` is whether it should now be pressed.
    pub fn on_press(mut self, f: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Uses `handle` as item `id`'s focus handle (an owner that moves focus to the item, like `AppFrame` returning
    /// focus from a hidden panel). Items without one keep theirs in keyed state.
    pub fn focus_handle(mut self, id: impl Into<SharedString>, handle: FocusHandle) -> Self {
        self.focus_handles.insert(id.into(), handle);
        self
    }
}

impl Styled for DockBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn item_id(id: &ElementId, item: &SharedString) -> ElementId {
    (id.clone(), item.clone()).into()
}

impl RenderOnce for DockBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let DockBar {
            id, side, top, bottom, active, default_active, on_active_change, pressed, on_press, mut focus_handles,
            style,
        } = self;
        let state = window.use_keyed_state((id.clone(), "active"), cx, move |_, _| default_active);
        let current: Option<SharedString> = match &active {
            Some(active) => active.clone(),
            None => state.read(cx).clone(),
        };
        let controlled = active.is_some();
        let top_len = top.len();
        let items: Vec<StripeItem> = top.into_iter().chain(bottom).collect();
        let is_on = |item: &StripeItem| match &pressed {
            Some(pressed) => pressed.contains(&item.id),
            None => current.as_ref() == Some(&item.id),
        };
        // The tab stop: the (first) pressed enabled item, else the first enabled one.
        let selected = match &pressed {
            Some(pressed) => pressed.first().cloned(),
            None => current.clone(),
        };
        let stop = items
            .iter()
            .position(|i| !i.disabled && Some(&i.id) == selected.as_ref())
            .or_else(|| items.iter().position(|i| !i.disabled));

        let handles: Vec<Option<FocusHandle>> = items
            .iter()
            .map(|item| {
                (!item.disabled).then(|| match focus_handles.remove(&item.id) {
                    Some(handle) => handle,
                    None => interaction::focus(&item_id(&id, &item.id), window, cx).handle,
                })
            })
            .collect();
        // The focused item keeps the tab stop while focus is inside (roving); else the selection's.
        let focused = handles.iter().position(|h| h.as_ref().is_some_and(|h| h.is_focused(window)));
        let stop = focused.or(stop);
        let keyboard = window.last_input_was_keyboard();
        let badges: Vec<Option<AnyElement>> = items
            .iter()
            .map(|item| {
                item.badge.map(|count| {
                    let label: SharedString = if count > 99 { "99+".into() } else { count.to_string().into() };
                    exact_line_with(label, 10., None, Some(FontWeight::SEMIBOLD), window).into_any_element()
                })
            })
            .collect();

        let press: Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)> = {
            let state = state.clone();
            let has_pressed = pressed.is_some();
            Rc::new(move |item: &SharedString, on: bool, window: &mut Window, cx: &mut App| {
                if has_pressed {
                    if let Some(f) = &on_press {
                        f(item, !on, window, cx);
                    }
                    return;
                }
                let next = (!on).then(|| item.clone());
                if !controlled {
                    let next = next.clone();
                    state.update(cx, |value, cx| {
                        *value = next;
                        cx.notify();
                    });
                }
                if let Some(f) = &on_active_change {
                    f(next.as_ref(), window, cx);
                }
                if let Some(f) = &on_press {
                    f(item, !on, window, cx);
                }
            })
        };

        let theme = cx.theme();
        let c = theme.color;
        let radius = theme.radius.field;
        let highlight = theme.depth.highlight.clone();
        let tip_side = match side {
            DockSide::Left => Side::Right,
            DockSide::Right => Side::Left,
        };
        let keys = {
            let handles = handles.clone();
            let disabled: Vec<bool> = items.iter().map(|i| i.disabled).collect();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(from) = handles.iter().position(|h| h.as_ref().is_some_and(|h| h.is_focused(window))) else {
                    return;
                };
                let key = event.keystroke.key.as_str();
                if let Some(to) = crate::util::roving(key, "down", "up", from, handles.len(), |i| disabled[i]) {
                    cx.stop_propagation();
                    if let Some(handle) = &handles[to] {
                        window.focus(handle, cx);
                    }
                }
            }
        };

        let mut buttons: Vec<AnyElement> = Vec::with_capacity(items.len() + 1);
        for (index, ((item, handle), badge)) in items.into_iter().zip(handles).zip(badges).enumerate() {
            if index == top_len {
                buttons.push(div().flex_1().into_any_element());
            }
            let on = is_on(&item);
            let visible = keyboard && handle.as_ref().is_some_and(|h| h.is_focused(window));
            let (fg, muted, hover) = (c.fg, c.fg_muted, c.hover);
            let selector = item.id.clone();
            let base = div()
                .id(item_id(&id, &item.id))
                .debug_selector(move || format!("stripe-{selector}"))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(32.))
                .rounded(px(radius))
                .text_color(if on { fg } else { muted })
                .child(Icon::new(item.icon).size(sp(16.)))
                .children(badge.map(|label| {
                    div()
                        .absolute()
                        .top(px(-2.))
                        .right(px(-2.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(sp(14.))
                        .min_w(sp(14.))
                        .px(sp(2.))
                        .rounded_full()
                        .bg(c.hover_2)
                        .text_color(c.fg_muted)
                        .text_size(px(10.))
                        .line_height(px(10.))
                        .child(label)
                }))
                .when(visible, |this| this.child(interaction::focus_ring(radius, c.focus_ring)));
            let button = match handle {
                Some(handle) => {
                    let press = press.clone();
                    let target = item.id.clone();
                    base.track_focus(&handle.tab_stop(stop == Some(index)))
                        .cursor_pointer()
                        .when(!on, |this| this.hover(move |s| s.bg(hover).text_color(fg)))
                        .on_click(move |_, window, cx| press(&target, on, window, cx))
                }
                None => base.opacity(0.45).cursor_not_allowed(),
            };
            let button = if on { Surface::on(button, highlight.clone(), radius).into_any_element() } else { button.into_any_element() };
            buttons.push(
                Tooltip::new(item_id(&id, &SharedString::from(format!("{}-tip", item.id))), item.label)
                    .side(tip_side)
                    .child(button)
                    .into_any_element(),
            );
        }
        if top_len == buttons.len() {
            buttons.push(div().flex_1().into_any_element());
        }

        let mut root = div().flex().flex_col().flex_none().w(sp(44.)).py(sp(4.));
        root.style().refine(&style);
        root.child(
            div()
                .id((id.clone(), "toolbar"))
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .items_center()
                .gap(sp(4.))
                .on_key_down(keys)
                .children(buttons),
        )
    }
}
