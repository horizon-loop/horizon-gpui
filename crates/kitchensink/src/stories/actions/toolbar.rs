//! Web preview stories `Toolbar/*`, `ToolbarSearch/*`, `ToolbarSeparator/*`
//! (`horizon-ui/.design-sync/previews/Toolbar.tsx`, `ToolbarSearch.tsx`, `ToolbarSeparator.tsx`).

use super::{canvas, column};
use crate::registry::{Story, element_fn};
use gpui::{App, IntoElement, ParentElement, Styled, px};
use horizon_actions::prelude::*;
use horizon_core::prelude::*;

fn key(id: &'static str, label: &'static str, icon: IconName) -> Key {
    Key::new(id, icon).label(label)
}

/// The web `<Toolbar />` demo (canvas tools).
pub(crate) fn canvas_tools(id: &'static str) -> Toolbar {
    Toolbar::new(id)
        .aria_label("Canvas tools")
        .child(key("select", "Select", IconName::Pointer))
        .child(key("text", "Text", IconName::Type))
        .child(key("note", "Note", IconName::StickyNote).default_pressed(true).live(KeyLive::Live))
        .child(key("image", "Image", IconName::Image))
        .child(key("link", "Link", IconName::Link))
        .child(key("draw", "Draw", IconName::PenLine))
        .child(ToolbarSeparator::new())
        .child(key("grid", "Grid", IconName::Grid))
        .child(key("layout", "Layout", IconName::Layout))
        .child(ToolbarSeparator::new())
        .child(ToolbarSearch::new("search").shortcut(["⌘", "K"]))
        .child(ToolbarSeparator::new())
        .child(key("zoom-out", "Zoom out", IconName::ZoomOut))
        .child(key("fit", "Fit", IconName::Scan))
        .child(key("zoom-in", "Zoom in", IconName::ZoomIn))
}

pub const CANVAS_TOOLS: Story = Story {
    component: "Toolbar",
    story: "CanvasTools",
    width: 836.,
    height: 88.,
    build: |_, _| element_fn(|_, _| column(12.).child(canvas_tools("canvas"))),
};

pub const RUN_CONTROLS: Story = Story {
    component: "Toolbar",
    story: "RunControls",
    width: 226.,
    height: 88.,
    build: |_, _| element_fn(|_, _| column(12.).child(super::key::run_controls())),
};

pub const COMPACT: Story = Story {
    component: "Toolbar",
    story: "Compact",
    width: 452.,
    height: 74.,
    build: |_, _| {
        element_fn(|_, _| {
            column(12.).child(
                Toolbar::new("compact")
                    .size(KeySize::Sm)
                    .aria_label("Compact")
                    .child(key("select", "Select", IconName::Pointer))
                    .child(key("text", "Text", IconName::Type).shape(KeyShape::Round))
                    .child(ToolbarSeparator::new())
                    .child(key("zoom-in", "Zoom in", IconName::ZoomIn).state(ControlState::Hover))
                    .child(key("zoom-out", "Zoom out", IconName::ZoomOut).state(ControlState::Pressed))
                    .child(key("fit", "Fit", IconName::Scan).state(ControlState::Focused))
                    .child(key("grid", "Grid", IconName::Grid).disabled(true))
                    .child(ToolbarSeparator::new())
                    .child(ToolbarSearch::new("search").width(160.).shortcut(["⌘", "K"])),
            )
        })
    },
};

pub const DARK_THEME: Story = Story {
    component: "Toolbar",
    story: "DarkTheme",
    width: 836.,
    height: 112.,
    build: |_, _| element_fn(|_, cx| canvas(column(12.).pb(px(40.)), cx).child(canvas_tools("canvas"))),
};

pub const SEARCH_STANDALONE: Story = Story {
    component: "ToolbarSearch",
    story: "Standalone",
    width: 312.,
    height: 124.,
    build: |_, _| {
        element_fn(|_, _| {
            column(12.)
                .child(ToolbarSearch::new("search").shortcut(["⌘", "K"]))
                .child(ToolbarSearch::new("files").width(280.).placeholder("Search files and symbols").shortcut(["⌘", "P"]))
        })
    },
};

fn editor_tools(back_only: bool) -> Toolbar {
    let toolbar = Toolbar::new("editor").aria_label("Editor tools").child(key("back", "Back", IconName::ArrowLeft));
    let toolbar = if back_only { toolbar } else { toolbar.child(key("forward", "Forward", IconName::ArrowRight)) };
    toolbar
        .child(ToolbarSeparator::new())
        .child(ToolbarSearch::new("search").width(250.).placeholder("Search billing-service").shortcut(["⌘", "K"]))
}

pub const SEARCH_IN_TOOLBAR: Story = Story {
    component: "ToolbarSearch",
    story: "InToolbar",
    width: 404.,
    height: 88.,
    build: |_, _| element_fn(|_, _| column(12.).child(editor_tools(false))),
};

pub const SEARCH_COMPACT_AND_DISABLED: Story = Story {
    component: "ToolbarSearch",
    story: "CompactAndDisabled",
    width: 252.,
    height: 126.,
    build: |_, _| {
        element_fn(|_, _| {
            column(12.)
                .child(
                    Toolbar::new("compact")
                        .size(KeySize::Sm)
                        .aria_label("Compact search")
                        .child(ToolbarSearch::new("find").width(180.).placeholder("Find in file").shortcut(["⌘", "F"])),
                )
                .child(ToolbarSearch::new("indexing").width(220.).placeholder("Indexing…").shortcut(["⌘", "K"]).disabled(true))
        })
    },
};

pub const SEARCH_DARK_THEME: Story = Story {
    component: "ToolbarSearch",
    story: "DarkTheme",
    width: 356.,
    height: 164.,
    build: |_, _| {
        element_fn(|_, cx| {
            canvas(column(12.).pb(px(40.)), cx)
                .child(ToolbarSearch::new("search").shortcut(["⌘", "K"]))
                .child(editor_tools(true))
        })
    },
};

fn caption(text: &'static str, cx: &App) -> impl IntoElement + use<> {
    Text::new(text).size(TextSize::Xs).color(cx.theme().color.fg_muted)
}

fn edit_tools(paste: bool) -> Toolbar {
    let toolbar = Toolbar::new("edit")
        .aria_label("Edit tools")
        .child(key("undo", "Undo", IconName::Undo))
        .child(key("redo", "Redo", IconName::Redo))
        .child(ToolbarSeparator::new())
        .child(key("cut", "Cut", IconName::Cut))
        .child(key("copy", "Copy", IconName::Copy));
    let toolbar = if paste { toolbar.child(key("paste", "Paste", IconName::Clipboard)) } else { toolbar };
    toolbar.child(ToolbarSeparator::new()).child(key("delete", "Delete", IconName::Trash).tone(KeyTone::Danger))
}

pub const SEPARATOR_GROUPING_KEYS: Story = Story {
    component: "ToolbarSeparator",
    story: "GroupingKeys",
    width: 384.,
    height: 110.,
    build: |_, _| {
        element_fn(|_, cx| {
            column(8.)
                .child(edit_tools(true))
                .child(caption("Engraved separators split history, clipboard and destructive groups.", cx))
        })
    },
};

fn run_zoom(id: &'static str, label: &'static str, separator: bool) -> Toolbar {
    let toolbar = Toolbar::new(id)
        .size(KeySize::Sm)
        .aria_label(label)
        .child(key("run", "Run", IconName::Play))
        .child(key("debug", "Debug", IconName::Debug));
    let toolbar = if separator { toolbar.child(ToolbarSeparator::new()) } else { toolbar };
    toolbar.child(key("zoom-in", "Zoom in", IconName::ZoomIn)).child(key("zoom-out", "Zoom out", IconName::ZoomOut))
}

pub const SEPARATOR_WITH_AND_WITHOUT: Story = Story {
    component: "ToolbarSeparator",
    story: "WithAndWithout",
    width: 198.,
    height: 168.,
    build: |_, _| {
        element_fn(|_, cx| {
            column(8.)
                .child(caption("Without separator", cx))
                .child(run_zoom("without", "Without separators", false))
                .child(caption("With separator", cx))
                .child(run_zoom("with", "With separators", true))
        })
    },
};

pub const SEPARATOR_DARK_THEME: Story = Story {
    component: "ToolbarSeparator",
    story: "DarkTheme",
    width: 300.,
    height: 112.,
    build: |_, _| element_fn(|_, cx| canvas(column(8.).pb(px(40.)), cx).child(edit_tools(false))),
};
