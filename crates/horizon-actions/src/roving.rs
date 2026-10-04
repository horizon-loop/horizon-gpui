//! Roving focus (web Radix `RovingFocusGroup`, used by `Toolbar` and `SegmentedControl`): the group is one tab stop;
//! arrow keys move focus between its items, wrapping; Home and End jump to the ends. While no item is focused, the
//! tab stop is the caller's `active` item (the selected segment, Radix `active`), else the item focused last (Radix
//! `currentTabStopId`), else the first.
//!
//! The owner creates the item focus handles in its own render (keyed element state, so they survive frames), hands
//! each item its handle, and puts [`Roving::on_key_down`] on the group's root element.

use gpui::{App, ElementId, FocusHandle, KeyDownEvent, Window};
use std::rc::Rc;

/// The focus handles of one group's items, in order, each set as a tab stop or not.
#[derive(Clone)]
pub(crate) struct Roving {
    handles: Rc<[FocusHandle]>,
}

impl Roving {
    /// Handles for the items `keys` (stable domain ids) of the group `owner`; `active` takes the tab stop while no
    /// item is focused.
    pub(crate) fn new(
        owner: &ElementId,
        keys: impl IntoIterator<Item = ElementId>,
        active: Option<usize>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let keys: Vec<ElementId> = keys.into_iter().collect();
        let handles: Vec<FocusHandle> = keys
            .iter()
            .map(|key| {
                let slot = ElementId::from((owner.clone(), format!("hz-roving/{key}")));
                window.use_keyed_state(slot, cx, |_, cx| cx.focus_handle()).read(cx).clone()
            })
            .collect();
        // The last focused item, by key (indexes move when items come and go). Written without notifying: it only
        // matters for the next render, which any focus change triggers.
        let last = window.use_keyed_state(ElementId::from((owner.clone(), "hz-roving-last")), cx, |_, _| None::<ElementId>);
        let focused = handles.iter().position(|handle| handle.is_focused(window));
        if let Some(at) = focused {
            last.update(cx, |last, _| *last = Some(keys[at].clone()));
        }
        let remembered = last.read(cx).as_ref().and_then(|key| keys.iter().position(|k| k == key));
        let current = focused.or(active).or(remembered).unwrap_or(0);
        let handles = handles.into_iter().enumerate().map(|(i, handle)| handle.tab_stop(i == current)).collect();
        Roving { handles }
    }

    pub(crate) fn handle(&self, index: usize) -> FocusHandle {
        self.handles[index].clone()
    }

    /// Arrow keys (both axes, as Radix without an orientation), Home and End move focus inside the group.
    pub(crate) fn on_key_down(&self) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let handles = self.handles.clone();
        move |event, window, cx| {
            let keystroke = &event.keystroke;
            if keystroke.modifiers.modified() || handles.is_empty() {
                return;
            }
            let Some(at) = handles.iter().position(|handle| handle.is_focused(window)) else { return };
            let last = handles.len() - 1;
            let next = match keystroke.key.as_str() {
                "right" | "down" => if at == last { 0 } else { at + 1 },
                "left" | "up" => if at == 0 { last } else { at - 1 },
                "home" => 0,
                "end" => last,
                _ => return,
            };
            window.focus(&handles[next], cx);
            cx.stop_propagation();
        }
    }
}
