//! Fidelity stories for `horizon-navigation` (cargo feature `navigation`). Owned by the navigation slice; see
//! `crate::registry`. `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them with
//! `--theme dark` only.

pub mod accordion;
pub mod action_bar;
pub mod breadcrumbs;
pub mod collapsible;
mod fixtures;
pub mod pagination;
pub mod sidebar;
pub mod stepper;
pub mod tabs;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    accordion::PLAIN,
    accordion::CARD_SINGLE,
    accordion::MULTIPLE_OPEN,
    accordion::DARK_THEME,
    action_bar::DEFAULT,
    action_bar::SELECTION_ACTIONS,
    action_bar::FLOATING,
    action_bar::DARK_THEME,
    breadcrumbs::DEFAULT,
    breadcrumbs::ALL_ITEMS,
    breadcrumbs::OVERFLOW_MENU_OPEN,
    breadcrumbs::SIZES,
    breadcrumbs::DARK_THEME,
    collapsible::OPEN,
    collapsible::CLOSED,
    collapsible::CAPS_GROUP,
    collapsible::INLINE_LINK,
    collapsible::DARK_THEME,
    pagination::DEFAULT,
    pagination::POSITIONS,
    pagination::FEW_PAGES,
    pagination::WIDER_SIBLINGS,
    pagination::DARK_THEME,
    sidebar::DEFAULT,
    sidebar::NESTED_PROJECTS,
    sidebar::COLLAPSED_RAIL,
    sidebar::DARK_THEME,
    sidebar::STATUS_MARKED_ACTIONS,
    stepper::DEFAULT,
    stepper::WITH_STEP_CONTENT,
    stepper::LAST_STEP,
    stepper::DARK_THEME,
    tabs::ACTIVE_PANEL_CHANGES,
    tabs::ACTIVE_PANEL_CHECKS,
    tabs::STANDALONE_PANEL,
    tabs::PANEL_DARK_THEME,
    tabs::PILL,
    tabs::UNDERLINE,
    tabs::CLOSABLE_EDITOR_TABS,
    tabs::WITH_ICONS_AND_COUNTS,
    tabs::DARK_THEME,
];
