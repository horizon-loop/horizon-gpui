//! Fidelity stories for `horizon-choice` (cargo feature `choice`). Owned by the choice slice; see `crate::registry`.
//! `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them with `--theme dark` only.

mod file_drop;
mod radio;
mod slider;
mod swatch;
mod switch;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    radio::RADIO_DEFAULT,
    radio::RADIO_STATES,
    radio::RADIO_DARK_THEME,
    radio::GROUP_VERTICAL,
    radio::GROUP_HORIZONTAL,
    radio::GROUP_DISABLED,
    radio::GROUP_DARK_THEME,
    switch::DEFAULT,
    switch::SIZES,
    switch::STATES,
    switch::DARK_THEME,
    slider::DEFAULT,
    slider::RANGE_AND_MARKS,
    slider::STATES,
    slider::DARK_THEME,
    swatch::DEFAULT,
    swatch::STATES,
    #[cfg(feature = "fields")]
    swatch::IN_FORM_FIELD,
    swatch::DARK_THEME,
    file_drop::DEFAULT,
    file_drop::INTERACTION,
    file_drop::PROGRESS,
    file_drop::DARK_THEME,
];
