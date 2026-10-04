//! Fidelity stories for `horizon-tables` (cargo feature `tables`). Owned by the tables slice; see `crate::registry`.
//! Ports of `horizon-ui/.design-sync/previews/{ChangeTable,DataGrid,FilteredTable,PropertyGrid,
//! ResourceTable,Timeline,TrackList,Tree}.tsx`. `DarkTheme` stories paint the dark canvas themselves; compare them in
//! dark only. Animations that would be caught mid-cycle by a shot (skeleton shimmer, timeline pulse, syncing dots)
//! render at rest.

pub(crate) mod data;
mod grids;
mod lists;

use crate::registry::Story;

pub const STORIES: &[Story] = &[
    grids::CHANGE_ALL_FIELDS,
    grids::CHANGE_CHANGES_ONLY,
    grids::CHANGE_RATE_TABLE_REFACTOR,
    grids::CHANGE_DARK_THEME,
    grids::GRID_SORTED_WITH_SELECTION,
    grids::GRID_COMPACT,
    grids::GRID_LOADING,
    grids::GRID_EMPTY,
    grids::GRID_DARK_THEME,
    grids::FILTERED_ONE_CHIP,
    grids::FILTERED_MENU_OPEN,
    grids::FILTERED_NO_MATCH,
    grids::FILTERED_DARK_THEME,
    grids::RESOURCES_RESOURCES,
    grids::RESOURCES_ALL_HEALTHY,
    grids::RESOURCES_EMPTY,
    grids::RESOURCES_DARK_THEME,
    lists::PROPERTY_GROUPED,
    lists::PROPERTY_COLLAPSIBLE_GROUPS,
    lists::PROPERTY_FLAT_EDITABLE,
    lists::PROPERTY_DARK_THEME,
    lists::TIMELINE_DEPLOY_PIPELINE,
    lists::TIMELINE_WITH_FAILURE,
    lists::TIMELINE_CUSTOM_ICONS,
    lists::TIMELINE_DARK_THEME,
    lists::TRACK_PROJECTS,
    lists::TRACK_DENSE,
    lists::TRACK_WITH_ICONS,
    lists::TRACK_DARK_THEME,
    lists::TREE_PROJECT_TREE,
    lists::TREE_VCS_STATUS,
    lists::TREE_UNFOCUSED_SELECTION,
    lists::TREE_DARK_THEME,
];
