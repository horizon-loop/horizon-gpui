//! Web preview stories `DockBar/*` and `DockPanel/*` (`horizon-ui/.design-sync/previews/`). Stories
//! that embed a `Terminal` need the `editor` feature; without it the body shows a placeholder line.

use super::fixtures::{caption, demo_problems, demo_tree_entity, dock_bar};
use crate::registry::{Story, element_fn};
use gpui::{AnyElement, App, AppContext, Div, Entity, IntoElement, ParentElement, Styled, div, px};
use horizon_core::prelude::*;
use horizon_shell::prelude::*;
use horizon_tables::Tree;

/// Web `row`: `display flex; gap 24; padding 16; height 340; align-items stretch`.
fn row(gap: f32) -> Div {
    div().flex().gap(px(gap)).p(px(16.)).h(px(340.))
}

fn captioned(label: &'static str, bar: DockBar, cx: &App) -> Div {
    div().flex().flex_col().gap(px(8.)).child(caption(label, cx)).child(div().flex().flex_1().child(bar))
}

/// The web DockPanel demo: "Files", Reveal / Collapse / Hide, the demo tree.
pub fn files_panel(id: &'static str, tree: &Entity<Tree>) -> DockPanel {
    DockPanel::new(id, "Files")
        .actions([
            IconButton::new((gpui::ElementId::from(id), "reveal"), IconName::Locate).label("Reveal").size(Size::Sm),
            IconButton::new((gpui::ElementId::from(id), "collapse"), IconName::Collapse).label("Collapse").size(Size::Sm),
            IconButton::new((gpui::ElementId::from(id), "hide"), IconName::Minus).label("Hide").size(Size::Sm),
        ])
        .child(tree.clone())
}

pub const BAR_LEFT_AND_RIGHT: Story = Story {
    component: "DockBar",
    story: "LeftAndRight",
    width: 325.,
    height: 340.,
    build: |_, _| {
        element_fn(|_, cx| {
            row(24.)
                .child(captioned("Left, Files open", dock_bar("left", DockSide::Left).default_active("files"), cx))
                .child(captioned("Right, Apollo open", dock_bar("right", DockSide::Right).default_active("apollo"), cx))
                .child(captioned("Nothing open", dock_bar("none", DockSide::Left), cx))
        })
    },
};

pub const BAR_MULTIPLE_PRESSED: Story = Story {
    component: "DockBar",
    story: "MultiplePressed",
    width: 296.,
    height: 340.,
    build: |_, _| {
        element_fn(|_, cx| {
            let (mut top, bottom) = super::fixtures::stripe_right();
            top[2] = top[2].clone().disabled(true);
            row(24.)
                .child(captioned(
                    "Files and Console open together",
                    dock_bar("multi", DockSide::Left).pressed(["files", "console"]),
                    cx,
                ))
                .child(captioned(
                    "Disabled item",
                    DockBar::new("disabled").side(DockSide::Right).top(top).bottom(bottom).default_active("database"),
                    cx,
                ))
        })
    },
};

pub const BAR_WITH_TOOL_WINDOW: Story = Story {
    component: "DockBar",
    story: "WithToolWindow",
    width: 338.,
    height: 340.,
    build: |_, cx| {
        let tree = demo_tree_entity("tree", cx);
        element_fn(move |_, _| {
            row(6.)
                .child(dock_bar("left", DockSide::Left).default_active("files"))
                .child(files_panel("files", &tree).w(px(256.)))
        })
    },
};

pub const BAR_DARK_THEME: Story = Story {
    component: "DockBar",
    story: "DarkTheme",
    width: 520.,
    height: 340.,
    build: |_, cx| {
        let tree = demo_tree_entity("tree", cx);
        element_fn(move |_, cx| {
            row(6.)
                .bg(cx.theme().color.canvas)
                .child(dock_bar("left", DockSide::Left).default_active("files"))
                .child(files_panel("files", &tree).w(px(256.)))
                .child(div().flex_1())
                .child(dock_bar("right", DockSide::Right).default_active("apollo"))
        })
    },
};

// ---- DockPanel -----------------------------------------------------------------------------------------------------

/// A `Terminal` with the web demo lines (or a placeholder line without the `editor` feature).
#[cfg(feature = "editor")]
pub fn terminal(id: &'static str, lines: Vec<horizon_editor::TerminalLine>, cx: &mut App) -> gpui::AnyView {
    cx.new(|cx| horizon_editor::Terminal::new(id, cx).lines(lines).cwd(horizon_editor::demo::CWD)).into()
}

#[cfg(feature = "editor")]
pub fn demo_terminal(id: &'static str, cx: &mut App) -> gpui::AnyView {
    terminal(id, horizon_editor::demo::terminal(), cx)
}

#[cfg(not(feature = "editor"))]
pub fn demo_terminal(_id: &'static str, cx: &mut App) -> gpui::AnyView {
    cx.new(|_| FramePane::new(|_, _| div().p(px(14.)).child("Terminal (build with the `editor` feature)"))).into()
}

/// The body for a view that fills the panel body.
pub fn fill(view: impl IntoElement) -> AnyElement {
    div().flex().flex_col().flex_1().min_h_0().child(view).into_any_element()
}

fn run_tabs() -> [DockPanelTab; 2] {
    [DockPanelTab::new("console", "Console"), DockPanelTab::new("issues", "Issues").count(3)]
}

fn panel_row() -> Div {
    div().flex().gap(px(16.)).p(px(16.)).pb(px(24.)).h(px(360.))
}

pub const PANEL_PROJECT_TREE: Story = Story {
    component: "DockPanel",
    story: "ProjectTree",
    width: 800.,
    height: 360.,
    build: |_, cx| {
        let tree = demo_tree_entity("tree", cx);
        let problems = cx.new(|cx| ProblemsList::new("problems", demo_problems(), cx).corner_radii(0., 14.));
        element_fn(move |_, _| {
            panel_row().child(files_panel("files", &tree).w(px(288.))).child(
                DockPanel::new("issues", "Issues")
                    .flex_1()
                    .tabs([DockPanelTab::new("file", "This file").count(3), DockPanelTab::new("project", "All files").count(7)])
                    .default_active_tab("file")
                    .child(fill(problems.clone())),
            )
        })
    },
};

pub const PANEL_CONSOLE_WITH_TABS: Story = Story {
    component: "DockPanel",
    story: "ConsoleWithTabs",
    width: 800.,
    height: 300.,
    build: |_, cx| {
        let term = demo_terminal("term", cx);
        element_fn(move |_, _| {
            panel_row().h(px(300.)).child(
                DockPanel::new("run", "Run")
                    .flex_1()
                    .tabs(run_tabs())
                    .default_active_tab("console")
                    .actions([
                        IconButton::new("rerun", IconName::Play).label("Rerun").size(Size::Sm),
                        IconButton::new("hide", IconName::Minus).label("Hide").size(Size::Sm),
                    ])
                    .child(fill(term.clone())),
            )
        })
    },
};

pub const PANEL_DARK_THEME: Story = Story {
    component: "DockPanel",
    story: "DarkTheme",
    width: 800.,
    height: 360.,
    build: |_, cx| {
        let tree = demo_tree_entity("tree", cx);
        let term = demo_terminal("term", cx);
        element_fn(move |_, cx| {
            panel_row()
                .pb(px(32.))
                .bg(cx.theme().color.canvas)
                .child(files_panel("files", &tree).w(px(288.)))
                .child(
                    DockPanel::new("run", "Run")
                        .flex_1()
                        .tabs(run_tabs())
                        .default_active_tab("console")
                        .child(fill(term.clone())),
                )
        })
    },
};
