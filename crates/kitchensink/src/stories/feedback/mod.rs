//! Fidelity stories for `horizon-feedback` (cargo feature `feedback`). Owned by the feedback slice; see
//! `crate::registry`. Web previews: `horizon-ui/.design-sync/previews/<Comp>.tsx`. `DarkTheme` stories
//! paint the dark canvas themselves, as the web ones do; compare them with `--theme dark` only.
//!
//! Animated components (Loader, Skeleton, indeterminate progress, the active step's spinner) start their animations
//! at the web's resting frame, which is what the web shots show (the fidelity page renders with reduced motion).

mod alerts;
mod progress;
mod states;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    alerts::BANNER_DEFAULT,
    alerts::BANNER_TONES,
    alerts::BANNER_WITH_ACTION,
    alerts::BANNER_DARK_THEME,
    alerts::INLINE_ALERT_DEFAULT,
    alerts::INLINE_ALERT_TONES,
    alerts::INLINE_ALERT_DARK_THEME,
    states::CONFIRM_DANGER,
    states::CONFIRM_ACCENT,
    states::CONFIRM_DARK_THEME,
    states::EMPTY_DEFAULT,
    states::EMPTY_NO_RESULTS,
    states::EMPTY_WITH_ACTIONS,
    states::EMPTY_DARK_THEME,
    states::ERROR_DEFAULT,
    states::ERROR_STACK_EXPANDED,
    states::ERROR_WITH_ACTIONS,
    states::ERROR_DARK_THEME,
    states::TOASTER_STACK,
    states::TOASTER_DARK_THEME,
    progress::LOADER_VARIANTS,
    progress::LOADER_APOLLO_TONE,
    progress::LOADER_DARK_THEME,
    progress::BAR_DEFAULT,
    progress::BAR_TONES,
    progress::BAR_SIZES,
    progress::BAR_DARK_THEME,
    progress::RING_DEFAULT,
    progress::RING_TONES,
    progress::RING_SIZES_AND_CONTENT,
    progress::RING_DARK_THEME,
    progress::STEPS_HORIZONTAL,
    progress::STEPS_VERTICAL,
    progress::STEPS_DARK_THEME,
    progress::SKELETON_LINES,
    progress::SKELETON_SHAPES,
    progress::SKELETON_LIST_ITEM,
    progress::SKELETON_DARK_THEME,
];
