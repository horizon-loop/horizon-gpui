//! Fidelity stories for `horizon-fields` (cargo feature `fields`). Owned by the fields slice; see `crate::registry`.
//! Every web preview story of the slice (`horizon-ui/.design-sync/previews/<Comp>.tsx`) plus the two
//! `TextField` stories that needed `FormField`. `DarkTheme` stories paint the dark canvas themselves, as the web ones
//! do; compare them with `--theme dark` only.

mod choice;
mod form;
mod text;

use crate::registry::Story;
use gpui::{App, Div, Styled, div, px};
use horizon_core::ActiveTheme;

pub const STORIES: &[Story] = &[
    text::TEXT_AREA_DEFAULT,
    text::TEXT_AREA_STATES,
    text::TEXT_AREA_IN_FORM_FIELD,
    text::TEXT_AREA_DARK,
    text::SEARCH_DEFAULT,
    text::SEARCH_SIZES,
    text::SEARCH_STATES,
    text::SEARCH_DARK,
    text::NUMBER_DEFAULT,
    text::NUMBER_SIZES,
    text::NUMBER_STATES,
    text::NUMBER_DARK,
    text::TEXT_FIELD_IN_FORM_FIELD,
    text::TEXT_FIELD_DARK,
    choice::SELECT_DEFAULT,
    choice::SELECT_OPEN,
    choice::SELECT_SIZES_AND_STATES,
    choice::SELECT_DARK,
    choice::COMBOBOX_DEFAULT,
    choice::COMBOBOX_OPEN,
    choice::COMBOBOX_STATES,
    choice::COMBOBOX_DARK,
    choice::TAG_INPUT_DEFAULT,
    choice::TAG_INPUT_AT_LIMIT,
    choice::TAG_INPUT_DARK,
    form::FORM_FIELD_VALIDATION,
    form::FORM_FIELD_HORIZONTAL,
    #[cfg(feature = "choice")]
    form::FORM_FIELD_WITH_OTHER_CONTROLS,
    form::FORM_FIELD_DARK,
    form::INLINE_EDIT_DEFAULT,
    form::INLINE_EDIT_STATES,
    form::INLINE_EDIT_DARK,
    form::SHORTCUT_DEFAULT,
    form::SHORTCUT_STATES,
    form::SHORTCUT_DARK,
];

/// The web previews' `col`: `display: flex; flex-direction: column; gap; padding: 16; width`.
pub(crate) fn col(gap: f32, width: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).p(px(16.)).w(px(width))
}

/// `col` on `var(--color-hz-canvas)` (the `DarkTheme` stories).
pub(crate) fn dark_col(gap: f32, width: f32, cx: &App) -> Div {
    col(gap, width).bg(cx.theme().color.canvas)
}
