//! Fidelity stories for `horizon-overlays` (cargo feature `overlays`). Owned by the overlays slice; see `crate::registry`.
//! `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them with `--theme dark` only.
//!
//! The web previews portal their overlays out of the story box, so `fidelity/stories.txt` shoots every story as a
//! viewport (`vp=WxH`: the whole web page, and a native window of the same size): modal overlays (dialog, sheet,
//! palette dialog) at [`VIEWPORT`], which they centre or dock against; floating ones (popover, hover card, menus) at
//! 640 x 560.
//!
//! Stories that use other slices' components (FormField, Select: `fields`; Switch: `choice`; ResourceChip, Avatar:
//! `data`) are compiled in only with those features: `KS_FEATURES=overlays,fields,choice,data`.
//!
//! Overlays open with an entry motion (web `hz-overlay-motion`, `hz-slide-*`); the web shot is taken 300 ms after
//! mount, when it has settled. Headless shots draw twice right away, so stories render the settled frame:
//! [`settled`] turns the window's motion off.

mod command_palette;
mod context_menu;
mod dialog;
mod dropdown_menu;
mod glass;
#[cfg(feature = "data")]
mod hover_card;
mod popover;
#[cfg(any(feature = "fields", feature = "choice"))]
mod sheet;

use crate::registry::Story;
use gpui::{App, Div, IntoElement, Styled, div, px};
use horizon_core::prelude::*;

pub const STORIES: &[Story] = &[
    command_palette::DIALOG_OPEN,
    command_palette::QUERY_WITH_MATCHES,
    command_palette::EMPTY_QUERY_GROUPED,
    command_palette::NO_RESULTS,
    command_palette::DARK_THEME,
    context_menu::FILE_ACTIONS,
    context_menu::EDITOR_WITH_MODEL_RADIO,
    context_menu::DARK_THEME,
    #[cfg(feature = "fields")]
    dialog::RENAME_FILE,
    dialog::DESTRUCTIVE_NOT_DISMISSIBLE,
    #[cfg(all(feature = "fields", feature = "choice"))]
    dialog::LARGE_FORM,
    #[cfg(feature = "fields")]
    dialog::DARK_THEME,
    dropdown_menu::DEFAULT,
    dropdown_menu::SUBMENU_OPEN,
    dropdown_menu::CUSTOM_TRIGGER_RADIO,
    dropdown_menu::DARK_THEME,
    #[cfg(feature = "data")]
    hover_card::DEFAULT,
    #[cfg(feature = "data")]
    hover_card::PERSON_CARD,
    #[cfg(feature = "data")]
    hover_card::DARK_THEME,
    #[cfg(feature = "fields")]
    popover::DEFAULT,
    #[cfg(all(feature = "fields", feature = "choice"))]
    popover::ARROW_CENTERED,
    popover::BELOW_TRIGGER,
    #[cfg(feature = "fields")]
    popover::DARK_THEME,
    #[cfg(feature = "fields")]
    sheet::RIGHT,
    #[cfg(feature = "fields")]
    sheet::LEFT,
    #[cfg(feature = "fields")]
    sheet::BOTTOM,
    #[cfg(feature = "choice")]
    sheet::CUSTOM_CONTENT,
    #[cfg(feature = "fields")]
    sheet::DARK_THEME,
    glass::MENU,
    glass::POPOVER,
    glass::DIALOG,
    glass::PALETTE,
];

/// Web `stage`: `padding: 24; min-height: <min_h>; background: canvas`.
fn stage(min_h: f32, cx: &App) -> Div {
    div().flex().flex_col().items_start().p(px(24.)).min_h(px(min_h)).size_full().bg(cx.theme().color.canvas)
}

/// Web `<span className="text-hz-sm text-hz-fg-muted">Workspace content behind the …</span>`.
fn behind(text: &'static str, cx: &App) -> impl IntoElement {
    Text::new(text).size(TextSize::Sm).color(cx.theme().color.fg_muted)
}

/// Story windows show the settled frame (see the module docs).
fn settled(cx: &mut App) {
    cx.global_mut::<Theme>().reduced_motion = true;
}

/// A modal story window: the browser viewport the web overlay centres in (`fidelity/stories.txt`).
const VIEWPORT: (f32, f32) = (900., 660.);
