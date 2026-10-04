//! Web preview stories `CommandPalette/*` (`horizon-ui/.design-sync/previews/CommandPalette.tsx`).
//! Inline stories fit the web box (608 x 620); `DialogOpen` is modal, shot in a 1280 x 900 window (see `mod.rs`).

use super::{VIEWPORT, behind, settled, stage};
use crate::registry::{ElementFn, Story, element_fn};
use gpui::{App, AppContext, ParentElement, Window};
use horizon_overlays::prelude::*;
use horizon_overlays::DEFAULT_TABS;

fn palette(query: &'static str, inline: bool, window: &mut Window, cx: &mut App) -> gpui::Entity<CommandPalette> {
    cx.new(|cx| {
        CommandPalette::new("palette", window, cx)
            .items(default_command_items())
            .tabs(DEFAULT_TABS)
            .placeholder("Search files, symbols and actions")
            .default_query(query)
            .hotkey(false)
            .inline(inline)
            .default_open(!inline)
    })
}

fn inline_story(query: &'static str, window: &mut Window, cx: &mut App) -> ElementFn {
    let palette = palette(query, true, window, cx);
    element_fn(move |_, cx| stage(620., cx).child(palette.clone()))
}

pub const DIALOG_OPEN: Story = Story {
    component: "CommandPalette",
    story: "DialogOpen",
    width: VIEWPORT.0,
    height: VIEWPORT.1,
    build: |window, cx| {
        settled(cx);
        let palette = palette("rate", false, window, cx);
        element_fn(move |_, cx| stage(620., cx).child(behind("Workspace content behind the palette", cx)).child(palette.clone()))
    },
};

pub const QUERY_WITH_MATCHES: Story = Story {
    component: "CommandPalette",
    story: "QueryWithMatches",
    width: 608.,
    height: 620.,
    build: |window, cx| inline_story("rate", window, cx),
};

pub const EMPTY_QUERY_GROUPED: Story = Story {
    component: "CommandPalette",
    story: "EmptyQueryGrouped",
    width: 608.,
    height: 620.,
    build: |window, cx| inline_story("", window, cx),
};

pub const NO_RESULTS: Story = Story {
    component: "CommandPalette",
    story: "NoResults",
    width: 608.,
    height: 620.,
    build: |window, cx| inline_story("zzq", window, cx),
};

pub const DARK_THEME: Story = Story {
    component: "CommandPalette",
    story: "DarkTheme",
    width: 608.,
    height: 620.,
    build: |window, cx| inline_story("rate", window, cx),
};
