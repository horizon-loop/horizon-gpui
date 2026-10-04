//! Fidelity stories for `horizon-shell` (cargo feature `shell`). Owned by the shell slice; see `crate::registry`.
//! Ports of `horizon-ui/.design-sync/previews/{AppFrame,DockBar,DockPanel,EditorTabs,PathBar,
//! ProblemsList,RunControl,SettingsLayout,StatusBar,StatusBarItem,TitleBar}.tsx`. `DarkTheme` stories paint the dark
//! canvas themselves; compare them in dark only. Stories embedding a CodeEditor / Terminal need the `editor` feature,
//! the AppFrame Apollo chat the `chat` feature (`--features shell,editor,chat`); without them those slots show a
//! placeholder line.

mod bars;
pub(crate) mod dock;
pub(crate) mod fixtures;
pub(crate) mod frame;
pub(crate) mod lists;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    frame::APOLLO_SESSION,
    frame::DEFAULTS,
    frame::ISSUES_DOCKED,
    frame::DARK_THEME,
    dock::BAR_LEFT_AND_RIGHT,
    dock::BAR_MULTIPLE_PRESSED,
    dock::BAR_WITH_TOOL_WINDOW,
    dock::BAR_DARK_THEME,
    dock::PANEL_PROJECT_TREE,
    dock::PANEL_CONSOLE_WITH_TABS,
    dock::PANEL_DARK_THEME,
    lists::TABS_DIRTY_PREVIEW_PINNED,
    lists::TABS_WITH_ACTIONS,
    lists::TABS_DARK_THEME,
    bars::PATH_DEFAULT,
    bars::PATH_VARIANTS,
    bars::PATH_DARK_THEME,
    lists::PROBLEMS_GROUPED_BY_FILE,
    lists::PROBLEMS_FLAT_EVERY_SEVERITY,
    lists::PROBLEMS_DARK_THEME,
    bars::RUN_STATUSES,
    bars::RUN_CONFIGURATIONS,
    bars::RUN_DARK_THEME,
    lists::SETTINGS_APOLLO_MODELS,
    lists::SETTINGS_SEARCH_MODIFIED,
    lists::SETTINGS_EDITOR_GENERAL,
    lists::SETTINGS_DARK_THEME,
    bars::STATUS_DEFAULT,
    bars::STATUS_PROGRESS,
    bars::STATUS_CUSTOM_ITEMS,
    bars::STATUS_DARK_THEME,
    bars::ITEM_TONES,
    bars::ITEM_WITH_ICONS,
    bars::ITEM_DARK_THEME,
    bars::TITLE_MAC_IDLE,
    bars::TITLE_APOLLO_WORKING,
    bars::TITLE_WINDOWS_BUILDING,
    bars::TITLE_LINUX_DEBUGGING,
    bars::TITLE_DARK_THEME,
];
