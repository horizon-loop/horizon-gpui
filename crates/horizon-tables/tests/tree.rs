//! Tree behaviour: expand/collapse (chevron, double click, Right/Left), roving keys with selection following focus,
//! skipping disabled rows, typeahead, Enter activation, and the virtualized mode building only visible rows.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Render, SharedString, Styled,
    TestAppContext, VisualTestContext, Window, div, px,
};
use horizon_core::prelude::*;
use horizon_tables::prelude::*;

fn nodes() -> Vec<TreeNode> {
    vec![
        TreeNode::new("app", "app").kind(FileKind::Module).children([
            TreeNode::new("app/src", "src").kind(FileKind::Folder).children([
                TreeNode::new("app/src/Invoice.kt", "Invoice.kt").kind(FileKind::Kotlin),
                TreeNode::new("app/src/Locked.kt", "Locked.kt").kind(FileKind::Kotlin).disabled(true),
                TreeNode::new("app/src/Rate.kt", "Rate.kt").kind(FileKind::Kotlin),
            ]),
            TreeNode::new("app/README.md", "README.md").kind(FileKind::Md),
        ]),
        TreeNode::new("docs", "docs").kind(FileKind::Folder).children([TreeNode::new("docs/guide.md", "guide.md")]),
    ]
}

struct Host {
    tree: Entity<Tree>,
    events: Vec<TreeEvent>,
    _subscription: gpui::Subscription,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(300.)).h(px(600.)).child(self.tree.clone())
    }
}

fn host(cx: &mut TestAppContext, build: impl FnOnce(Tree) -> Tree + 'static, all: Vec<TreeNode>) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light))));
    let (host, cx) = cx.add_window_view(move |_, cx| {
        let tree = cx.new(|cx| build(Tree::new("tree", all, cx)));
        let subscription = cx.subscribe(&tree, |host: &mut Host, _, event: &TreeEvent, _| host.events.push(event.clone()));
        Host { tree, events: Vec::new(), _subscription: subscription }
    });
    cx.run_until_parked();
    (host, cx)
}

fn tree(host: &Entity<Host>, cx: &mut VisualTestContext) -> Entity<Tree> {
    host.read_with(cx, |host, _| host.tree.clone())
}

fn visible(tree: &Entity<Tree>, cx: &mut VisualTestContext) -> Vec<String> {
    tree.read_with(cx, |tree, _| tree.visible_ids().iter().map(|id| id.to_string()).collect())
}

fn selected(tree: &Entity<Tree>, cx: &mut VisualTestContext) -> Option<String> {
    tree.read_with(cx, |tree, _| tree.selected().map(|id| id.to_string()))
}

/// A click (`count` 1) or a double click (`count` 2: the second press carries click count 2, as the platform sends).
fn click_selector(cx: &mut VisualTestContext, selector: &'static str, count: usize) {
    let position = cx.debug_bounds(selector).expect("drawn").center();
    for click_count in 1..=count {
        let (button, modifiers) = (MouseButton::Left, Modifiers::none());
        cx.simulate_event(MouseDownEvent { position, modifiers, button, click_count, first_mouse: false });
        cx.simulate_event(MouseUpEvent { position, modifiers, button, click_count });
    }
    cx.run_until_parked();
}

fn focus(tree: &Entity<Tree>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let handle = tree.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn chevron_expands_and_collapses(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, |tree| tree, nodes());
    let tree = tree(&host, cx);
    assert_eq!(visible(&tree, cx), ["app", "docs"]);

    click_selector(cx, "toggle-app", 1);
    assert_eq!(visible(&tree, cx), ["app", "app/src", "app/README.md", "docs"]);
    assert_eq!(selected(&tree, cx), None, "the chevron toggles without selecting");
    assert!(host.read_with(cx, |h, _| h.events.contains(&TreeEvent::Expand(vec!["app".into()]))));

    click_selector(cx, "toggle-app/src", 1);
    assert_eq!(visible(&tree, cx).len(), 7);

    click_selector(cx, "toggle-app", 1);
    assert_eq!(visible(&tree, cx), ["app", "docs"], "collapsing hides every descendant");
    assert!(tree.read_with(cx, |t, _| t.is_expanded("app/src")), "inner groups keep their state");
}

#[gpui::test]
fn click_selects_and_double_click_toggles(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, |tree| tree, nodes());
    let tree = tree(&host, cx);
    click_selector(cx, "tree-docs", 1);
    assert_eq!(selected(&tree, cx).as_deref(), Some("docs"));
    click_selector(cx, "tree-docs", 2);
    assert!(tree.read_with(cx, |t, _| t.is_expanded("docs")));
    assert!(host.read_with(cx, |h, _| h.events.contains(&TreeEvent::Activate("docs".into()))));
}

#[gpui::test]
fn arrow_keys_expand_collapse_and_move(cx: &mut TestAppContext) {
    let (_host, cx) = host(cx, |tree| tree.default_selected("app"), nodes());
    let tree = tree(&_host, cx);
    focus(&tree, cx);

    cx.simulate_keystrokes("right");
    assert!(tree.read_with(cx, |t, _| t.is_expanded("app")), "Right opens a closed group");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app"));
    cx.simulate_keystrokes("right");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app/src"), "Right on an open group moves to its first child");
    cx.simulate_keystrokes("right right");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app/src/Invoice.kt"));
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app/src/Rate.kt"), "Down skips the disabled row");
    cx.simulate_keystrokes("left");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app/src"), "Left on a leaf moves to the parent");
    cx.simulate_keystrokes("left");
    assert!(!tree.read_with(cx, |t, _| t.is_expanded("app/src")), "Left closes an open group");
    cx.simulate_keystrokes("end");
    assert_eq!(selected(&tree, cx).as_deref(), Some("docs"));
    cx.simulate_keystrokes("home");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app"));
}

#[gpui::test]
fn typeahead_and_enter(cx: &mut TestAppContext) {
    let (host, cx) = host(cx, |tree| tree.default_expanded(["app", "app/src"]).default_selected("app"), nodes());
    let tree = tree(&host, cx);
    focus(&tree, cx);
    cx.simulate_keystrokes("r");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app/src/Rate.kt"));
    cx.simulate_keystrokes("r");
    assert_eq!(selected(&tree, cx).as_deref(), Some("app/README.md"), "a repeated letter cycles");
    cx.simulate_keystrokes("enter");
    assert!(host.read_with(cx, |h, _| h.events.contains(&TreeEvent::Activate("app/README.md".into()))));
}

#[gpui::test]
fn virtualized_tree_builds_visible_rows_only(cx: &mut TestAppContext) {
    let all: Vec<TreeNode> = (0..1000).map(|i| TreeNode::new(format!("n{i}"), format!("node {i}"))).collect();
    let (_host, cx) = host(cx, |tree| tree.height(300.), all);
    assert!(cx.debug_bounds("tree-n0").is_some());
    assert!(cx.debug_bounds("tree-n999").is_none());
    let tree = tree(&_host, cx);
    focus(&tree, cx);
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert_eq!(selected(&tree, cx).as_deref(), Some("n999"));
    assert!(cx.debug_bounds("tree-n999").is_some(), "End scrolls the last row into view");
    let _ = SharedString::default();
}
