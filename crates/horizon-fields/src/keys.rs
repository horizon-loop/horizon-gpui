//! Key bindings of the fields crate, bound once on first use (no `init` call for apps to forget).
//!
//! The text controls embed gpui-base's `Input`, whose own bindings sit in the deeper `Input` key context and win over
//! anything bound on an enclosing element. Keys the input consumes silently in single-line mode (Up / Down) are bound
//! as `<Ctx> > Input`: the same depth as the input's bindings, registered later, so they win. Keys the input
//! propagates when it has nothing to do (Escape) are bound on the enclosing context, so IME composition still
//! gets them first.

use gpui::{App, Global, KeyBinding, actions};

actions!(horizon_fields, [
    /// Move the highlight up (Combobox) or step up (NumberField).
    Up,
    /// Move the highlight down (Combobox) or step down (NumberField).
    Down,
    /// Cancel (InlineEdit), close the list (Combobox), or Tab out of a Select list.
    Cancel,
    /// Highlight the first option (Select list).
    First,
    /// Highlight the last option (Select list).
    Last,
    /// Choose the highlighted option (Select list).
    Confirm,
    /// Remove the last tag (TagInput, Backspace in an empty input).
    RemoveLast,
]);

pub(crate) const INLINE_EDIT: &str = "HzInlineEdit";
pub(crate) const COMBOBOX: &str = "HzCombobox";
pub(crate) const NUMBER_FIELD: &str = "HzNumberField";
pub(crate) const LISTBOX: &str = "HzListbox";
pub(crate) const TAG_INPUT: &str = "HzTagInput";

struct Bound;
impl Global for Bound {}

/// Binds the crate's keys the first time any fields control is created.
pub(crate) fn ensure(cx: &mut App) {
    if cx.has_global::<Bound>() {
        return;
    }
    cx.set_global(Bound);
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(INLINE_EDIT)),
        KeyBinding::new("up", Up, Some("HzCombobox > Input")),
        KeyBinding::new("down", Down, Some("HzCombobox > Input")),
        KeyBinding::new("escape", Cancel, Some(COMBOBOX)),
        KeyBinding::new("up", Up, Some("HzNumberField > Input")),
        KeyBinding::new("down", Down, Some("HzNumberField > Input")),
        KeyBinding::new("up", Up, Some(LISTBOX)),
        KeyBinding::new("down", Down, Some(LISTBOX)),
        KeyBinding::new("home", First, Some(LISTBOX)),
        KeyBinding::new("end", Last, Some(LISTBOX)),
        KeyBinding::new("enter", Confirm, Some(LISTBOX)),
        KeyBinding::new("space", Confirm, Some(LISTBOX)),
        // Deeper than gpui-base Root's Tab focus cycling: the list closes and focus returns to the trigger.
        KeyBinding::new("tab", Cancel, Some(LISTBOX)),
        KeyBinding::new("shift-tab", Cancel, Some(LISTBOX)),
        KeyBinding::new("up", Up, Some("HzTagInput > Input")),
        KeyBinding::new("down", Down, Some("HzTagInput > Input")),
        KeyBinding::new("escape", Cancel, Some(TAG_INPUT)),
        // The input lets Backspace through only at the start of its text.
        KeyBinding::new("backspace", RemoveLast, Some(TAG_INPUT)),
    ]);
}
