//! Fidelity stories for `horizon-core` components (cargo feature `basics`). Owned by the basics slice (CoreLook); see
//! `crate::registry`. `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them with
//! `--theme dark` only (the web story forces dark in both themes).

mod badge;
mod button;
mod card;
mod checkbox;
mod foundations;
mod icons;
mod scroll;
mod spinner;
mod tag;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    button::VARIANTS,
    button::SIZES,
    button::STATES,
    button::WITH_ICONS,
    button::DARK_THEME,
    button::ICON_VARIANTS,
    button::ICON_SELECTED,
    button::ICON_SIZES,
    button::ICON_STATES,
    button::ICON_DARK_THEME,
    card::ELEVATIONS,
    card::INTERACTIVE,
    card::WITH_ACTIONS_AND_FOOTER,
    card::STAT_CARDS,
    card::DARK_THEME,
    tag::PLAIN,
    tag::CATEGORIES,
    tag::REMOVABLE,
    tag::WITH_ICONS,
    tag::DARK_THEME,
    icons::ICONS_COMMON,
    icons::ICONS_DEVELOPMENT,
    icons::ICONS_AI_AND_AGENTS,
    icons::ICONS_STATUS,
    icons::ICONS_DARK_THEME,
    icons::FILE_ICON_FOLDERS,
    icons::FILE_ICON_LANGUAGES,
    icons::FILE_ICON_DATA_AND_CONFIG,
    icons::FILE_ICON_IN_FILE_LIST,
    icons::FILE_ICON_DARK_THEME,
    foundations::KBD_SIZES,
    foundations::KBD_COMBINATIONS,
    foundations::KBD_SHORTCUT_LIST,
    foundations::KBD_DARK_THEME,
    foundations::DIVIDER_HORIZONTAL,
    foundations::DIVIDER_DASHED,
    foundations::DIVIDER_WITH_LABEL,
    foundations::DIVIDER_VERTICAL,
    foundations::DIVIDER_DARK_THEME,
    foundations::TRAY_TOOLBAR_TRAY,
    foundations::TRAY_COMPACT,
    foundations::TRAY_AI_TRAY,
    foundations::TRAY_DARK_THEME,
    foundations::GROOVE_VERTICAL_IN_TRAY,
    foundations::GROOVE_SMALL_TRAY,
    foundations::GROOVE_HORIZONTAL,
    foundations::GROOVE_DARK_THEME,
    foundations::STACK_BUILD_SUMMARY,
    foundations::STACK_GAPS,
    foundations::STACK_ALIGNMENT,
    foundations::STACK_DARK_THEME,
    foundations::INLINE_CHIPS,
    foundations::INLINE_JUSTIFY,
    foundations::INLINE_WRAP,
    foundations::INLINE_ICON_AND_LABEL,
    foundations::INLINE_DARK_THEME,
    spinner::TONES,
    spinner::SIZES,
    spinner::IN_CONTEXT,
    spinner::DARK_THEME,
    badge::SOFT,
    badge::SOLID,
    badge::OUTLINE,
    badge::SMALL_WITH_ICON,
    badge::DARK_THEME,
    checkbox::DEFAULT,
    checkbox::STATES,
    checkbox::SETTINGS_GROUP,
    checkbox::DARK_THEME,
    scroll::SCROLL_FILE_LIST,
    scroll::SCROLL_LOG_OUTPUT,
    scroll::SCROLL_DARK_THEME,
    scroll::SPLIT_HORIZONTAL,
    scroll::SPLIT_VERTICAL,
    scroll::SPLIT_FIXED_SECOND,
    scroll::SPLIT_DARK_THEME,
];
