//! Web preview stories `PropertyGrid/*`, `Timeline/*`, `TrackList/*`, `Tree/*`.

use super::data::*;
use crate::registry::{Story, element_fn};
use gpui::{App, AppContext, Div, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_tables::prelude::*;

/// Web `pad`: `padding: 16` (with the story's `maxWidth`).
fn pad(max_width: f32) -> Div {
    div().flex().flex_col().p(px(16.)).max_w(px(max_width))
}

/// Web DarkTheme wrapper: `pad` without the max width, on `bg-hz-canvas`, filling the story box.
fn dark(cx: &App) -> Div {
    div().flex().flex_col().p(px(16.)).size_full().bg(cx.theme().color.canvas)
}

// PropertyGrid --------------------------------------------------------------------------------------------------

pub const PROPERTY_GROUPED: Story = Story {
    component: "PropertyGrid",
    story: "Grouped",
    width: 190.,
    height: 240.,
    build: |window, cx| {
        let grid = cx.new(|cx| PropertyGrid::new("service", service(), window, cx));
        element_fn(move |_, _| pad(420.).child(grid.clone()))
    },
};

pub const PROPERTY_COLLAPSIBLE_GROUPS: Story = Story {
    component: "PropertyGrid",
    story: "CollapsibleGroups",
    width: 190.,
    height: 162.,
    build: |window, cx| {
        let grid = cx.new(|cx| {
            PropertyGrid::new("service", service(), window, cx).collapsible_groups(true).default_open_groups(["General"])
        });
        element_fn(move |_, _| pad(420.).child(grid.clone()))
    },
};

pub const PROPERTY_FLAT_EDITABLE: Story = Story {
    component: "PropertyGrid",
    story: "FlatEditable",
    width: 185.,
    height: 162.,
    build: |window, cx| {
        let rows = [
            PropertyRow::new("Branch", "main").mono(true),
            PropertyRow::new("Commit", "9f3c2a1").mono(true).editable(true),
            PropertyRow::new("Author", "Ada Lovelace"),
            PropertyRow::new("Changed files", "6").mono(true),
            PropertyRow::new("Reviewer", "Apollo"),
        ];
        let grid = cx.new(|cx| PropertyGrid::new("commit", rows, window, cx));
        element_fn(move |_, _| pad(420.).child(grid.clone()))
    },
};

pub const PROPERTY_DARK_THEME: Story = Story {
    component: "PropertyGrid",
    story: "DarkTheme",
    width: 190.,
    height: 240.,
    build: |window, cx| {
        let grid = cx.new(|cx| PropertyGrid::new("service", service(), window, cx).collapsible_groups(true));
        element_fn(move |_, cx| dark(cx).child(grid.clone()))
    },
};

// Timeline ------------------------------------------------------------------------------------------------------

pub const TIMELINE_DEPLOY_PIPELINE: Story = Story {
    component: "Timeline",
    story: "DeployPipeline",
    width: 217.,
    height: 292.,
    build: |_, _| element_fn(|_, _| pad(420.).child(Timeline::new("deploy", deploy()).animated(false))),
};

pub const TIMELINE_WITH_FAILURE: Story = Story {
    component: "Timeline",
    story: "WithFailure",
    width: 264.,
    height: 220.,
    build: |_, _| element_fn(|_, _| pad(420.).child(Timeline::new("agent", agent_run()))),
};

pub const TIMELINE_CUSTOM_ICONS: Story = Story {
    component: "Timeline",
    story: "CustomIcons",
    width: 252.,
    height: 180.,
    build: |_, _| {
        element_fn(|_, _| {
            use TimelineStatus::Done;
            pad(420.).child(Timeline::new(
                "release",
                [
                    TimelineItem::new("1", "Branch created")
                        .time("Mon 10:02")
                        .description("release/2.4 from main")
                        .status(Done)
                        .icon(IconName::GitBranch),
                    TimelineItem::new("2", "Apollo review")
                        .time("Mon 10:20")
                        .description("3 suggestions, 1 accepted")
                        .status(Done)
                        .icon(IconName::Sparkles),
                    TimelineItem::new("3", "Merged")
                        .time("Mon 11:45")
                        .description("Squash-merged by Grace Hopper")
                        .status(Done)
                        .icon(IconName::Check),
                ],
            ))
        })
    },
};

pub const TIMELINE_DARK_THEME: Story = Story {
    component: "Timeline",
    story: "DarkTheme",
    width: 264.,
    height: 220.,
    build: |_, _| element_fn(|_, cx| dark(cx).child(Timeline::new("agent", agent_run()))),
};

// TrackList -----------------------------------------------------------------------------------------------------

pub const TRACK_PROJECTS: Story = Story {
    component: "TrackList",
    story: "Projects",
    width: 308.,
    height: 212.,
    build: |_, cx| {
        let list = cx.new(|cx| TrackList::new("projects", projects(), cx).default_value("kotlin-service"));
        element_fn(move |_, _| pad(360.).child(list.clone()))
    },
};

pub const TRACK_DENSE: Story = Story {
    component: "TrackList",
    story: "Dense",
    width: 238.,
    height: 136.,
    build: |_, cx| {
        let items = [
            TrackItem::new("open", "Open project").trailing("⌘O"),
            TrackItem::new("recent", "Recent").description("6 items"),
            TrackItem::new("clone", "Clone repository").trailing("⌘⇧C"),
            TrackItem::new("disabled", "Close project").disabled(true),
        ];
        let list = cx.new(|cx| TrackList::new("file-menu", items, cx).dense(true).default_value("recent"));
        element_fn(move |_, _| pad(360.).child(list.clone()))
    },
};

pub const TRACK_WITH_ICONS: Story = Story {
    component: "TrackList",
    story: "WithIcons",
    width: 320.,
    height: 140.,
    build: |_, cx| {
        let items = [
            TrackItem::new("fast", "Apollo Fast").icon(IconName::Bot).description("Quick edits and lookups"),
            TrackItem::new("balanced", "Apollo Balanced").icon(IconName::Bot).description("Default for most tasks"),
            TrackItem::new("deep", "Apollo Deep").icon(IconName::Sparkles).description("Multi-file refactors"),
        ];
        let list = cx.new(|cx| TrackList::new("agents", items, cx).default_value("balanced"));
        element_fn(move |_, _| pad(360.).child(list.clone()))
    },
};

pub const TRACK_DARK_THEME: Story = Story {
    component: "TrackList",
    story: "DarkTheme",
    width: 308.,
    height: 212.,
    build: |_, cx| {
        let list = cx.new(|cx| TrackList::new("projects", projects(), cx).default_value("billing-api"));
        element_fn(move |_, cx| dark(cx).child(list.clone()))
    },
};

// Tree ----------------------------------------------------------------------------------------------------------

pub const TREE_PROJECT_TREE: Story = Story {
    component: "Tree",
    story: "ProjectTree",
    width: 277.,
    height: 330.,
    build: |_, cx| {
        let (nodes, expanded) = project_tree();
        let tree = cx.new(|cx| Tree::new("project", nodes, cx).default_expanded(expanded).default_selected(PROJECT_SELECTED));
        element_fn(move |_, _| pad(340.).child(tree.clone()))
    },
};

fn vcs(cx: &mut App, selected: &'static str, focused: bool) -> gpui::Entity<Tree> {
    cx.new(|cx| {
        Tree::new("changes", vcs_tree(), cx).default_expanded(["app", "app/src"]).default_selected(selected).focused(focused)
    })
}

pub const TREE_VCS_STATUS: Story = Story {
    component: "Tree",
    story: "VcsStatus",
    width: 261.,
    height: 278.,
    build: |_, cx| {
        let tree = vcs(cx, "app/src/InvoiceService.kt", true);
        element_fn(move |_, _| pad(340.).child(tree.clone()))
    },
};

pub const TREE_UNFOCUSED_SELECTION: Story = Story {
    component: "Tree",
    story: "UnfocusedSelection",
    width: 261.,
    height: 278.,
    build: |_, cx| {
        let tree = vcs(cx, "app/src/RateTable.kt", false);
        element_fn(move |_, _| pad(340.).child(tree.clone()))
    },
};

pub const TREE_DARK_THEME: Story = Story {
    component: "Tree",
    story: "DarkTheme",
    width: 261.,
    height: 278.,
    build: |_, cx| {
        let tree = vcs(cx, "app/src/InvoiceService.kt", true);
        element_fn(move |_, cx| dark(cx).child(tree.clone()))
    },
};
