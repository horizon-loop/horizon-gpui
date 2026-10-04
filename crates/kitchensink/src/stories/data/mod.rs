//! Fidelity stories for `horizon-data` (cargo feature `data`). Owned by the data slice; see `crate::registry`.
//! `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them in dark only.

mod metrics;
mod people;
mod pills;
mod status;

use crate::registry::Story;
use gpui::{Div, Styled, div, px};

/// Web story row: `display: flex; flex-wrap: wrap; align-items: center; gap; padding: 16`.
fn row(gap: f32) -> Div {
    div().flex().flex_wrap().items_center().gap(px(gap)).p(px(16.))
}

pub const STORIES: &[Story] = &[
    people::AVATAR_SIZES,
    people::AVATAR_INITIALS,
    people::AVATAR_PRESENCE,
    people::AVATAR_AGENT,
    people::AVATAR_DARK_THEME,
    people::STACK_DEFAULT,
    people::STACK_OVERFLOW,
    people::STACK_SIZES,
    people::STACK_DARK_THEME,
    pills::COUNTER_TONES,
    pills::COUNTER_OVERFLOW,
    pills::COUNTER_IN_CONTEXT,
    pills::COUNTER_DARK_THEME,
    pills::DELTA_BY_SIGN,
    pills::DELTA_TONES,
    pills::DELTA_ONLY,
    pills::DELTA_DARK_THEME,
    pills::CHIP_COLORS,
    pills::CHIP_MONOGRAM,
    pills::CHIP_CLICKABLE,
    pills::CHIP_DARK_THEME,
    metrics::SPARK_TONES,
    metrics::SPARK_LINE_ONLY,
    metrics::SPARK_SIZES,
    metrics::SPARK_FILL_WIDTH,
    metrics::SPARK_DARK_THEME,
    metrics::STAT_WITH_SPARKLINE,
    metrics::STAT_TONES,
    metrics::STAT_WITH_ICON,
    metrics::STAT_DARK_THEME,
    status::DOT_STATUSES,
    status::DOT_ONLY,
    status::DOT_SERVICE_LIST,
    status::DOT_DARK_THEME,
    status::PILL_STATUSES,
    status::PILL_WITH_DETAIL,
    status::PILL_IN_STATUS_BAR,
    status::PILL_DARK_THEME,
];
