//! Fidelity stories for `horizon-core` infra (cargo feature `infra`). Owned by the infra slice; see `crate::registry`.
//! `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them with `--theme dark` only.
//!
//! Not ported: `TextField/InFormField` and `TextField/DarkTheme` wrap fields in `FormField` (label, hint, message),
//! which belongs to the fields slice; they land with it.

mod text_field;
mod tooltip;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    text_field::DEFAULT,
    text_field::STATES,
    text_field::SIZES,
    tooltip::DEFAULT,
    tooltip::WITH_SHORTCUT_BELOW,
    tooltip::TEXT_ONLY_RIGHT,
    tooltip::DARK_THEME,
];
