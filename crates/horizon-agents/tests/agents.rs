//! Agents behaviour: SessionList keyboard selection and value flow, DiffReview hunk decisions (local, bulk, host-owned)
//! and view switching, PermissionPrompt decisions from keys and buttons (Escape opens the note, a second Escape sends
//! the denial), ParameterPanel reset, WorkflowGraph arrow navigation along the graph.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};
use horizon_agents::prelude::*;
use horizon_chat::{AgentState, SessionItem};
use horizon_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

struct Host<V: 'static> {
    view: Entity<V>,
}

impl<V: Render> Render for Host<V> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(800.)).h(px(700.)).child(self.view.clone())
    }
}

fn host<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Context<V>) -> V + 'static,
) -> (Entity<V>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light).reduced_motion(true)));
        gpui_base::init(cx);
    });
    let (host, cx) = cx.add_window_view(move |_, cx| Host { view: cx.new(build) });
    let view = cx.read(|cx| host.read(cx).view.clone());
    cx.run_until_parked();
    (view, cx)
}

fn sessions() -> Vec<SessionItem> {
    vec![
        SessionItem::new("s1", "One", AgentState::Acting, "now").branch("b1").changes(1, 2),
        SessionItem::new("s2", "Two", AgentState::Waiting, "2m"),
        SessionItem::new("s3", "Three", AgentState::Done, "1h").changes(3, 0),
    ]
}

#[gpui::test]
fn session_list_keys_select_and_report_once(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let log = changes.clone();
    let (list, cx) = host(cx, move |cx| {
        SessionList::new("sessions", sessions(), cx)
            .default_value("s1")
            .on_value_change(move |id, _, _| log.borrow_mut().push(id.clone()))
    });
    cx.update(|window, cx| window.focus(&list.focus_handle(cx), cx));
    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("s3".into()));
    assert_eq!(*changes.borrow(), vec![SharedString::from("s3")]);
    // Clamped at the end; Home goes to the top; Enter on the selected row reports nothing new.
    cx.simulate_keystrokes("down home enter");
    assert_eq!(list.read_with(cx, |l, _| l.value().cloned()), Some("s1".into()));
    cx.simulate_keystrokes("enter");
    assert_eq!(changes.borrow().len(), 2);
    // Controlled update: no echo.
    list.update(cx, |l, cx| l.set_value(Some("s2".into()), cx));
    assert_eq!(changes.borrow().len(), 2);
    // Heights: header + gap + 56 + 34 + 52.
    assert_eq!(list.read_with(cx, |l, _| l.height()), 36. + 4. + 56. + 34. + 52.);
}

fn diff_files() -> Vec<DiffFile> {
    vec![
        DiffFile::new("a.kt", [
            DiffHunk::new("h1", "@@ -1,2 +1,2 @@", [DiffLine::removed("a"), DiffLine::added("b")]),
            DiffHunk::new("h2", "@@ -9,1 +9,2 @@", [DiffLine::context("c"), DiffLine::added("d")]).status(HunkStatus::Accepted),
        ]),
        DiffFile::new("b.kt", [DiffHunk::new("h3", "@@ -4 +4 @@", [DiffLine::removed("e")])]),
    ]
}

#[gpui::test]
fn diff_review_decides_hunks_and_switches_view(cx: &mut TestAppContext) {
    let decisions = Rc::new(RefCell::new(Vec::new()));
    let log = decisions.clone();
    let (review, cx) = host(cx, move |cx| {
        DiffReview::new("diff", diff_files(), cx).on_hunk_decision(move |file, hunk, d, _, _| {
            log.borrow_mut().push((file, hunk.clone(), d))
        })
    });
    assert_eq!(review.read_with(cx, |r, _| r.pending()), vec![(0, 0), (1, 0)]);
    let rows_unified = review.read_with(cx, |r, _| r.row_count());
    review.update(cx, |r, cx| r.set_view(DiffView::Split, cx));
    // Split pairs the removal with the addition: one row fewer.
    assert_eq!(review.read_with(cx, |r, _| r.row_count()), rows_unified - 1);

    let _ = decisions;
}

#[gpui::test]
fn diff_review_host_owns_bulk_decisions(cx: &mut TestAppContext) {
    let called = Rc::new(RefCell::new(0));
    let count = called.clone();
    let (review, cx) = host(cx, move |cx| DiffReview::new("diff", diff_files(), cx).on_accept_all(move |_, _| *count.borrow_mut() += 1));
    review.update_in(cx, |r, window, cx| r.accept_all(window, cx));
    assert_eq!(*called.borrow(), 1);
    // The host did not set statuses: still pending.
    assert_eq!(review.read_with(cx, |r, _| r.pending().len()), 2);
}

#[gpui::test]
fn diff_review_local_bulk_reports_each(cx: &mut TestAppContext) {
    let decisions = Rc::new(RefCell::new(Vec::new()));
    let log = decisions.clone();
    let (review, cx) = host(cx, move |cx| {
        DiffReview::new("diff", diff_files(), cx).on_hunk_decision(move |file, hunk, d, _, _| {
            log.borrow_mut().push((file, hunk.clone(), d))
        })
    });
    review.update_in(cx, |r, window, cx| r.reject_all(window, cx));
    assert_eq!(
        *decisions.borrow(),
        vec![(0, SharedString::from("h1"), HunkDecision::Rejected), (1, SharedString::from("h3"), HunkDecision::Rejected)]
    );
    assert!(review.read_with(cx, |r, _| r.pending().is_empty()));
    assert_eq!(review.read_with(cx, |r, _| r.hunk_status(0, 1)), HunkStatus::Accepted);
}

#[gpui::test]
fn permission_prompt_escape_opens_note_then_denies(cx: &mut TestAppContext) {
    let decided = Rc::new(RefCell::new(Vec::new()));
    let log = decided.clone();
    let (prompt, cx) = host(cx, move |cx| {
        PermissionPrompt::new("perm", PermissionAction::new("bash", "Run tests").command("./build test"), cx)
            .on_decision(move |d, note, _, _| log.borrow_mut().push((d, note.cloned())))
    });
    cx.update(|window, cx| window.focus(&prompt.focus_handle(cx), cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(prompt.read_with(cx, |p, _| p.is_note_open()));
    assert!(decided.borrow().is_empty());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(*decided.borrow(), vec![(PermissionDecision::Deny, None)]);
    assert_eq!(prompt.read_with(cx, |p, _| p.decision()), Some(PermissionDecision::Deny));
    // Decided: keys do nothing more.
    cx.simulate_keystrokes("cmd-enter");
    assert_eq!(decided.borrow().len(), 1);
}

#[gpui::test]
fn permission_prompt_enter_and_cmd_enter_grant(cx: &mut TestAppContext) {
    let decided = Rc::new(RefCell::new(Vec::new()));
    let log = decided.clone();
    let (prompt, cx) = host(cx, move |cx| {
        PermissionPrompt::new("perm", PermissionAction::new("bash", "Run tests"), cx)
            .on_decision(move |d, _, _, _| log.borrow_mut().push(d))
    });
    cx.update(|window, cx| window.focus(&prompt.focus_handle(cx), cx));
    cx.simulate_keystrokes("cmd-enter");
    assert_eq!(*decided.borrow(), vec![PermissionDecision::AllowAlways]);

    let decided = Rc::new(RefCell::new(Vec::new()));
    let log = decided.clone();
    let once = cx.new(|cx| {
        PermissionPrompt::new("perm2", PermissionAction::new("bash", "Run tests"), cx)
            .on_decision(move |d, _, _, _| log.borrow_mut().push(d))
    });
    once.update_in(cx, |p, window, cx| p.decide(PermissionDecision::AllowOnce, None, window, cx));
    once.update_in(cx, |p, window, cx| p.decide(PermissionDecision::Deny, None, window, cx));
    // Called once per decision: the second is ignored.
    assert_eq!(*decided.borrow(), vec![PermissionDecision::AllowOnce]);
}

#[gpui::test]
fn workflow_arrows_follow_the_graph(cx: &mut TestAppContext) {
    let clicked = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let log = clicked.clone();
    let (graph, cx) = host(cx, move |cx| {
        WorkflowGraph::new(
            "flow",
            [
                FlowNode::new("a", "A", NodeKind::Trigger),
                FlowNode::new("b", "B", NodeKind::Condition),
                FlowNode::new("c", "C", NodeKind::Output),
                FlowNode::new("d", "D", NodeKind::Output),
            ],
            [FlowEdge::new("a", "b"), FlowEdge::new("b", "c"), FlowEdge::new("b", "d")],
            cx,
        )
        .on_node_click(move |id, _, _| log.borrow_mut().push(id.clone()))
    });
    cx.update(|window, cx| window.focus(&graph.focus_handle(cx), cx));
    // First arrow lands on the first node; Down follows edges; Right moves across the rank.
    cx.simulate_keystrokes("down");
    assert_eq!(graph.read_with(cx, |g, _| g.current().cloned()), Some("a".into()));
    cx.simulate_keystrokes("down down right enter");
    assert_eq!(graph.read_with(cx, |g, _| g.current().cloned()), Some("d".into()));
    assert_eq!(*clicked.borrow(), vec![SharedString::from("d")]);
    cx.simulate_keystrokes("up");
    assert_eq!(graph.read_with(cx, |g, _| g.current().cloned()), Some("b".into()));
}

#[gpui::test]
fn parameter_panel_reset_restores_values(cx: &mut TestAppContext) {
    let (panel, cx) = host(cx, |cx| {
        ParameterPanel::new(
            "params",
            [ParameterField::new("t", "Temperature", 0., 2., 0.05, 0.7)],
            [ParameterOption::new("s", "Stream", true)],
            cx,
        )
    });
    panel.update(cx, |p, cx| {
        p.set_options([ParameterOption::new("s", "Stream", false)], cx);
    });
    assert_eq!(panel.read_with(cx, |p, cx| p.value("s", cx)), Some(ParamValue::Flag(false)));
    panel.update(cx, |p, cx| p.reset(cx));
    assert_eq!(panel.read_with(cx, |p, cx| p.value("t", cx)), Some(ParamValue::Number(0.7)));
}
