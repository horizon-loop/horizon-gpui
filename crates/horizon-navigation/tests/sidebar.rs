//! Sidebar behaviour: nested parents toggle open, rows select, the rail shows only icon rows, arrow keys rove the
//! one tab stop, the collapse button reports and the owner can drive value and collapsed state.

mod common;

use common::*;
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use horizon_navigation::prelude::*;

fn sections() -> Vec<SidebarSection> {
    vec![
        SidebarSection::new("top").items([
            SidebarItem::new("new-chat", "New chat").icon(horizon_core::components::IconName::Plus),
        ]),
        SidebarSection::new("p").title("Projects").items([
            SidebarItem::new("projects", "Projects").icon(horizon_core::components::IconName::Folder).children([
                SidebarItem::new("billing", "billing-service"),
                SidebarItem::new("console", "web-console"),
            ]),
            SidebarItem::new("pulls", "Pull requests").icon(horizon_core::components::IconName::GitPullRequest),
        ]),
        SidebarSection::new("recents").title("Recents").items([SidebarItem::new("chat", "Explain retry backoff")]),
    ]
}

fn sidebar(cx: &mut TestAppContext, collapsed: bool) -> (Log, Entity<Sidebar>, VisualTestContext) {
    let log = log();
    let mut entity = None;
    let (value_log, collapsed_log) = (log.clone(), log.clone());
    let cx = open(cx, |_, cx| {
        let sidebar = cx.new(|cx| {
            Sidebar::new("sidebar", cx)
                .sections(sections())
                .default_value("pulls")
                .default_collapsed(collapsed)
                .on_value_change(move |id, _, _| value_log.borrow_mut().push(format!("value:{id}")))
                .on_collapsed_change(move |c, _, _| collapsed_log.borrow_mut().push(format!("collapsed:{c}")))
        });
        entity = Some(sidebar.clone());
        sidebar.into()
    });
    (log, entity.unwrap(), cx)
}

fn ids(sidebar: &Entity<Sidebar>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| sidebar.read(cx).visible_ids().iter().map(|s| s.to_string()).collect())
}

/// Row `i` of the expanded layout: header row 48px, then 36px rows with 2px gaps; section titles take 34px
/// (`pt-3` + 14px caps line + `pb-1` + 2px gap). Layout: new-chat | Projects title, projects, pulls | ...
fn row_center(y: f32) -> gpui::Point<gpui::Pixels> {
    at(100., y)
}

#[gpui::test]
fn parent_rows_toggle_their_children_and_leaf_rows_select(cx: &mut TestAppContext) {
    let (log, sidebar, mut cx) = sidebar(cx, false);
    assert_eq!(ids(&sidebar, &mut cx), ["new-chat", "projects", "pulls", "chat"]);
    // Keyboard: the collapse button is the first stop, then the one row stop: the active row ("pulls"). Up moves
    // to "projects", Enter opens it.
    tab(&mut cx);
    tab(&mut cx);
    press(&mut cx, "up");
    press(&mut cx, "enter");
    assert!(cx.update(|_, cx| sidebar.read(cx).is_open("projects")));
    assert_eq!(ids(&sidebar, &mut cx), ["new-chat", "projects", "billing", "console", "pulls", "chat"]);
    // Down into the children and select one.
    press(&mut cx, "down");
    press(&mut cx, "space");
    assert_eq!(taken(&log), ["value:billing"]);
    assert_eq!(cx.update(|_, cx| sidebar.read(cx).value().map(|v| v.to_string())), Some("billing".into()));
    // Home / End clamp to the ends; Up at the top stays.
    press(&mut cx, "home");
    press(&mut cx, "up");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["value:new-chat"]);
    press(&mut cx, "end");
    press(&mut cx, "down");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["value:chat"]);
}

#[gpui::test]
fn clicking_a_parent_toggles_it(cx: &mut TestAppContext) {
    let (log, sidebar, mut cx) = sidebar(cx, false);
    // new-chat row 48..84; Projects title 86..120; projects row 120..156.
    click(&mut cx, row_center(138.));
    assert!(cx.update(|_, cx| sidebar.read(cx).is_open("projects")));
    click(&mut cx, row_center(138.));
    assert!(!cx.update(|_, cx| sidebar.read(cx).is_open("projects")));
    assert!(taken(&log).is_empty(), "parents do not select");
}

#[gpui::test]
fn the_rail_shows_only_icon_rows_and_hides_children(cx: &mut TestAppContext) {
    let (_, sidebar, mut cx) = sidebar(cx, true);
    assert_eq!(ids(&sidebar, &mut cx), ["new-chat", "projects", "pulls"]);
    // In the rail a parent selects instead of opening (first stop: the expand button).
    tab(&mut cx);
    tab(&mut cx);
    press(&mut cx, "up");
    press(&mut cx, "enter");
    assert!(!cx.update(|_, cx| sidebar.read(cx).is_open("projects")));
    assert_eq!(cx.update(|_, cx| sidebar.read(cx).value().map(|v| v.to_string())), Some("projects".into()));
}

#[gpui::test]
fn the_collapse_button_reports_and_the_owner_can_drive_state(cx: &mut TestAppContext) {
    let (log, sidebar, mut cx) = sidebar(cx, false);
    // The panel button sits at the right of the 48px header row: 240 - 8 - 13.
    click(&mut cx, at(219., 24.));
    assert_eq!(taken(&log), ["collapsed:true"]);
    assert!(cx.update(|_, cx| sidebar.read(cx).collapsed()));
    cx.update(|_, cx| {
        sidebar.update(cx, |s, cx| {
            s.set_collapsed(false, cx);
            s.set_value("chat", cx);
        })
    });
    draw(&mut cx);
    assert!(!cx.update(|_, cx| sidebar.read(cx).collapsed()));
    assert!(taken(&log).is_empty(), "controlled updates are not echoed");
}
