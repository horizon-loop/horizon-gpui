//! DockBar, AppFrame and SettingsLayout behaviour: one open tool window (clicking it again closes it), pressed sets
//! report through `on_press`, arrows move focus and skip disabled items; the frame's stripes toggle its panels, Hide
//! returns focus to the stripe, the other bottom tool switches the panel; settings search filters and highlights,
//! selection reports once.

mod common;

use common::*;
use gpui::{AppContext, Context, InteractiveElement, Entity, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext, VisualTestContext, Window, div, px};
use horizon_core::components::IconName;
use horizon_shell::prelude::*;
use horizon_shell::default_settings_tree;

fn items() -> (Vec<StripeItem>, Vec<StripeItem>) {
    (
        vec![
            StripeItem::new("files", "Files", IconName::FolderTree),
            StripeItem::new("history", "History", IconName::GitCommit).disabled(true),
            StripeItem::new("outline", "Outline", IconName::Tree),
        ],
        vec![StripeItem::new("console", "Console", IconName::Terminal)],
    )
}

struct Bars {
    log: Log,
    pressed: Vec<SharedString>,
}

impl Render for Bars {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (top, bottom) = items();
        let (a, b) = (self.log.clone(), self.log.clone());
        let single = DockBar::new("single")
            .top(top.clone())
            .bottom(bottom.clone())
            .default_active("files")
            .on_active_change(move |id, _, _| a.borrow_mut().push(format!("active:{}", id.map_or("none", |s| s.as_ref()))));
        let weak = cx.entity().downgrade();
        let multi = DockBar::new("multi").top(top).bottom(bottom).pressed(self.pressed.clone()).on_press(
            move |id: &SharedString, next: bool, _, cx| {
                b.borrow_mut().push(format!("press:{id}:{next}"));
                let _ = weak.update(cx, |this, cx| {
                    if next { this.pressed.push(id.clone()) } else { this.pressed.retain(|p| p != id) }
                    cx.notify();
                });
            },
        );
        div().flex().h(px(400.)).child(single).child(multi)
    }
}

fn bars(cx: &mut TestAppContext) -> (Log, VisualTestContext) {
    let log = log();
    let host = log.clone();
    let cx = open(cx, move |_, cx| cx.new(|_| Bars { log: host, pressed: vec!["files".into()] }).into());
    (log, cx)
}

fn centre(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Point<gpui::Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} rendered")).center()
}

#[gpui::test]
fn one_open_tool_window_and_clicking_it_closes(cx: &mut TestAppContext) {
    let (log, mut cx) = bars(cx);
    // The first tab stop is the single bar's open item (Files): pressing it closes it, pressing again reopens.
    tab(&mut cx);
    press(&mut cx, "enter");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["active:none", "active:files"]);
    // Both bars render the same selectors; the last match is the pressed-set bar.
    let outline = centre(&mut cx, "stripe-outline");
    click(&mut cx, outline);
    click(&mut cx, outline);
    assert_eq!(taken(&log), ["press:outline:true", "press:outline:false"]);
}

#[gpui::test]
fn arrows_skip_disabled_items_and_enter_presses(cx: &mut TestAppContext) {
    let (log, mut cx) = bars(cx);
    tab(&mut cx);
    press(&mut cx, "down");
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["active:outline"], "Down from Files skips the disabled History");
    press(&mut cx, "end");
    press(&mut cx, "space");
    assert_eq!(taken(&log), ["active:console"]);
}

#[gpui::test]
fn pressed_sets_report_through_on_press(cx: &mut TestAppContext) {
    let (log, mut cx) = bars(cx);
    tab(&mut cx);
    tab(&mut cx);
    press(&mut cx, "enter");
    assert_eq!(taken(&log), ["press:files:false"], "the second bar's stop is its pressed item");
}

// ---- AppFrame ------------------------------------------------------------------------------------------------------

fn frame(cx: &mut TestAppContext) -> (Log, Entity<AppFrame>, VisualTestContext) {
    let log = log();
    let press_log = log.clone();
    let mut handle = None;
    let cx = open(cx, |_, cx| {
        let entity = cx.new(|cx| {
            let weak = cx.entity().downgrade();
            let slot = AppFrame::slot(&weak, PanelSlot::Left);
            let left = cx.new(|_| {
                FramePane::new(move |_, _| {
                    let slot = slot.clone();
                    DockPanel::new("files", "Files").flush(true).on_hide(move |w, cx| slot.hide(w, cx))
                })
            });
            let console = cx.new(|_| FramePane::new(|_, _| div().debug_selector(|| "console".into()).child("console")));
            let issues = cx.new(|_| FramePane::new(|_, _| div().debug_selector(|| "issues".into()).child("issues")));
            let right = cx.new(|_| FramePane::new(|_, _| div().debug_selector(|| "apollo".into()).child("apollo")));
            AppFrame::new("frame", cx)
                .left(left, cx)
                .right(right, cx)
                .bottom_tool_panel(BottomTool::Console, console, cx)
                .bottom_tool_panel(BottomTool::Issues, issues, cx)
                .on_tool_window_press(move |_, id, next, _, _| press_log.borrow_mut().push(format!("{id}:{next}")))
        });
        handle = Some(entity.clone());
        entity.into()
    });
    (log, handle.unwrap(), cx)
}

fn is_open(frame: &Entity<AppFrame>, slot: PanelSlot, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| frame.read(cx).is_open(slot))
}

#[gpui::test]
fn stripes_toggle_the_panels(cx: &mut TestAppContext) {
    let (log, frame, mut cx) = frame(cx);
    assert!(is_open(&frame, PanelSlot::Left, &mut cx), "left starts open");
    assert!(!is_open(&frame, PanelSlot::Right, &mut cx) && !is_open(&frame, PanelSlot::Bottom, &mut cx));
    let console = centre(&mut cx, "stripe-console");
    click(&mut cx, console);
    assert!(cx.debug_bounds("console").is_some(), "Console opens the bottom panel");
    let issues = centre(&mut cx, "stripe-issues");
    click(&mut cx, issues);
    assert!(cx.debug_bounds("issues").is_some() && cx.debug_bounds("console").is_none(), "Issues switches the tool");
    assert_eq!(cx.update(|_, cx| frame.read(cx).bottom_tool()), BottomTool::Issues);
    click(&mut cx, issues);
    assert!(!is_open(&frame, PanelSlot::Bottom, &mut cx), "pressing the open tool closes the panel");
    let apollo = centre(&mut cx, "stripe-apollo");
    click(&mut cx, apollo);
    assert!(cx.debug_bounds("apollo").is_some());
    let files = centre(&mut cx, "stripe-files");
    click(&mut cx, files);
    assert!(!is_open(&frame, PanelSlot::Left, &mut cx));
    assert_eq!(taken(&log), ["console:true", "issues:true", "issues:false", "apollo:true", "files:false"]);
}

#[gpui::test]
fn title_and_status_bars_reach_the_right_edge(cx: &mut TestAppContext) {
    // The frame caches each bar at the slot's size and lays the bar out against the available width: a bar that
    // shrinks to its content leaves its right group next to the left one.
    let mut cx = open(cx, |_, cx| {
        let status = cx.new(|_| {
            FramePane::new(|_, _| {
                StatusBar::new("status")
                    .left(div().child("billing"))
                    .right(div().debug_selector(|| "status-right".into()).child("UTF-8"))
            })
        });
        cx.new(|cx| AppFrame::new("frame", cx).status_bar(status)).into()
    });
    let width = cx.update(|window, _| window.viewport_size().width);
    // Both bars pad 12 on the right (mac title bar: no window buttons after the keys).
    let settings = cx.debug_bounds("hz-key:hz-frame-title-settings").expect("settings key rendered");
    assert_eq!(settings.right(), width - px(12.), "title bar keys sit at the right edge");
    let right = cx.debug_bounds("status-right").expect("status item rendered");
    assert_eq!(right.right(), width - px(12.), "status bar right items sit at the right edge");
}

#[gpui::test]
fn f6_cycles_regions_and_hide_returns_focus_to_the_stripe(cx: &mut TestAppContext) {
    let (_, frame, mut cx) = frame(cx);
    // Into the frame (the title bar's first key), then F6: left stripe, left panel (its first control: Hide).
    tab(&mut cx);
    press(&mut cx, "f6");
    press(&mut cx, "f6");
    press(&mut cx, "enter");
    assert!(!is_open(&frame, PanelSlot::Left, &mut cx), "Hide closes the slot");
    // Focus went back to the Files stripe button: Enter reopens the panel.
    press(&mut cx, "enter");
    assert!(is_open(&frame, PanelSlot::Left, &mut cx), "focus returned to the Files button");
}

// ---- SettingsLayout ------------------------------------------------------------------------------------------------

struct Settings {
    layout: Entity<SettingsLayout>,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().h(px(600.)).child(self.layout.clone())
    }
}

fn settings(cx: &mut TestAppContext) -> (Log, Entity<SettingsLayout>, VisualTestContext) {
    let log = log();
    let host = log.clone();
    let mut handle = None;
    let cx = open(cx, |_, cx| {
        let layout = cx.new(|cx| {
            SettingsLayout::new("settings", default_settings_tree(), cx)
                .on_selected_change(move |id, _, _| host.borrow_mut().push(format!("select:{id}")))
        });
        handle = Some(layout.clone());
        cx.new(|_| Settings { layout }).into()
    });
    (log, handle.unwrap(), cx)
}

fn visible(layout: &Entity<SettingsLayout>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| layout.read(cx).page_tree().read(cx).visible_ids().into_iter().map(|s| s.to_string()).collect())
}

#[gpui::test]
fn search_filters_the_tree_and_keeps_matches_in_context(cx: &mut TestAppContext) {
    let (_, layout, mut cx) = settings(cx);
    assert_eq!(visible(&layout, &mut cx).len(), 17, "every group starts open");
    cx.update(|window, cx| layout.update(cx, |l, cx| l.set_search("mo", window, cx)));
    draw(&mut cx);
    let shown = visible(&layout, &mut cx);
    assert!(shown.contains(&"apollo".to_string()) && shown.contains(&"apollo-models".to_string()), "{shown:?}");
    assert!(!shown.contains(&"build".to_string()), "non-matching leaves are hidden: {shown:?}");
    cx.update(|window, cx| layout.update(cx, |l, cx| l.set_search("zzz", window, cx)));
    draw(&mut cx);
    assert!(visible(&layout, &mut cx).is_empty());
    cx.update(|window, cx| layout.update(cx, |l, cx| l.set_search("", window, cx)));
    draw(&mut cx);
    assert_eq!(visible(&layout, &mut cx).len(), 17, "clearing restores the open groups");
}

#[gpui::test]
fn selecting_a_page_reports_once_and_set_selected_is_silent(cx: &mut TestAppContext) {
    let (log, layout, mut cx) = settings(cx);
    cx.update(|_, cx| layout.update(cx, |l, cx| l.set_selected("editor-font", cx)));
    draw(&mut cx);
    assert_eq!(cx.update(|_, cx| layout.read(cx).selected().to_string()), "editor-font");
    assert!(taken(&log).is_empty(), "controlled updates do not echo");
    let row = cx.debug_bounds("tree-build").expect("build row").center();
    click(&mut cx, row);
    assert_eq!(taken(&log), ["select:build"]);
}
