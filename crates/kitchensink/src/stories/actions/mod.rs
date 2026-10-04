//! Fidelity stories for `horizon-actions` (cargo feature `actions`). Owned by the actions slice; see `crate::registry`.
//! `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them with `--theme dark` only.

mod choice;
mod group;
mod key;
mod link;
mod toolbar;

use crate::registry::Story;
use gpui::{App, Div, Styled, div, px};
use horizon_core::ActiveTheme;

/// Web `row`: `display: flex; flex-wrap: wrap; align-items: center; gap; padding: 16`. Not wrapped here: the web
/// story box shrink-wraps its content, so its rows never wrap, while the native box is the web PNG size rounded to
/// whole px and can be a fraction narrower than the content (ButtonGroup/Attached: 344.3 px of content in 344).
fn row(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap)).p(px(16.))
}

/// Web `col` / `pad`: `display: flex; flex-direction: column; align-items: flex-start; gap; padding: 16`.
fn column(gap: f32) -> Div {
    div().flex().flex_col().items_start().gap(px(gap)).p(px(16.))
}

/// The web `DarkTheme` stories paint `var(--color-hz-canvas)` behind their content.
fn canvas(content: Div, cx: &App) -> Div {
    content.bg(cx.theme().color.canvas)
}

pub const STORIES: &[Story] = &[
    group::GROUP_ATTACHED,
    group::GROUP_SPACED,
    group::GROUP_DIALOG_FOOTER,
    group::GROUP_DARK_THEME,
    group::SPLIT_VARIANTS,
    group::SPLIT_SIZES,
    group::SPLIT_STATES,
    group::SPLIT_DARK_THEME,
    key::TONES,
    key::PRESSED_AND_LIVE,
    key::SIZES_AND_SHAPES,
    key::STATES,
    key::DARK_THEME,
    link::VARIANTS,
    link::INLINE_IN_TEXT,
    link::IN_FOOTER,
    link::DARK_THEME,
    choice::SEGMENTED_SIZES,
    choice::SEGMENTED_WITH_ICONS,
    choice::SEGMENTED_STATES,
    choice::SEGMENTED_DARK_THEME,
    choice::TOGGLE_OFF_AND_ON,
    choice::TOGGLE_WITH_ICONS,
    choice::TOGGLE_SIZES,
    choice::TOGGLE_STATES,
    choice::TOGGLE_DARK_THEME,
    toolbar::CANVAS_TOOLS,
    toolbar::RUN_CONTROLS,
    toolbar::COMPACT,
    toolbar::DARK_THEME,
    toolbar::SEARCH_STANDALONE,
    toolbar::SEARCH_IN_TOOLBAR,
    toolbar::SEARCH_COMPACT_AND_DISABLED,
    toolbar::SEARCH_DARK_THEME,
    toolbar::SEPARATOR_GROUPING_KEYS,
    toolbar::SEPARATOR_WITH_AND_WITHOUT,
    toolbar::SEPARATOR_DARK_THEME,
];
