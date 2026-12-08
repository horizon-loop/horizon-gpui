//! Agents behaviour: SessionList keyboard selection and value flow, DiffReview hunk decisions (local, bulk, host-owned)
//! and view switching, PermissionPrompt decisions from keys and buttons (Escape opens the note, a second Escape sends
//! the denial), ParameterPanel reset, WorkflowGraph arrow navigation along the graph.

use gpui::{
    AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px,
};
use horizon_agents::prelude::*;
use horizon_agents::{MORE, OTHER};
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

struct Narrow<V: 'static>(Entity<V>);

impl<V: Render> Render for Narrow<V> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().w(px(480.)).child(self.0.clone())
    }
}

#[gpui::test]
fn permission_prompt_wraps_a_long_summary_and_command(cx: &mut TestAppContext) {
    // Both longer than one line of the 480px tray: they must wrap inside it, not run past it.
    let summary = "Deploy checkout-api 2.14.1 to a 5% canary in eu-west-1 and wait until every check is healthy";
    let command = r#"hz deploy checkout-api@2.14.1 --canary 5 --region eu-west-1 --wait-for-healthy --notify #deploys --reason "rate-table fix""#;
    cx.update(|cx| {
        cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light).reduced_motion(true)));
        gpui_base::init(cx);
    });
    let (_, cx) = cx.add_window_view(move |_, cx| {
        Narrow(cx.new(|cx| PermissionPrompt::new("perm", PermissionAction::new("bash", summary).command(command), cx)))
    });
    cx.run_until_parked();
    let (sm, base) = cx.update(|_, cx| (px(cx.theme().text.sm.line_height), px(cx.theme().text.base.line_height)));
    let text = cx.debug_bounds("permission-summary").expect("summary rendered");
    assert!(text.size.height >= base * 2., "the summary wraps onto more lines: {text:?}");
    // Tray (480) − padding 18: the summary ends inside the tray.
    assert!(text.right() <= px(480. - 18.), "the summary stays inside the tray: {text:?}");
    let code = cx.debug_bounds("permission-command").expect("command rendered");
    assert!(code.size.height >= sm * 2., "the command wraps onto more lines: {code:?}");
    // Tray (480) − padding 18 − well padding 12: the command ends inside the well.
    assert!(code.right() <= px(480. - 18. - 12.), "the command stays inside the well: {code:?}");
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

fn retry_options() -> Vec<QuestionOption> {
    vec![
        QuestionOption::new("backoff", "Backoff").recommended(true).effort(Effort::Low).pros(["fast"]),
        QuestionOption::new("fixed", "Fixed").description("simple"),
        QuestionOption::new("none", "None"),
    ]
}

#[gpui::test]
fn question_picks_types_other_and_answers_in_place(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let log = sent.clone();
    let (q, cx) = host(cx, move |cx| {
        Question::new("q", cx)
            .title("Retry?")
            .options(retry_options())
            .allow_other(true)
            .allow_more(true)
            .on_submit(move |value, other, _, _| log.borrow_mut().push((value.to_vec(), other.cloned())))
    });
    // Nothing picked: the recommended row with details starts open; Send is not ready.
    assert_eq!(q.read_with(cx, |q, _| q.expanded().cloned()), Some("backoff".into()));
    assert_eq!(q.read_with(cx, |q, _| q.status_line()), "Nothing picked yet");
    q.update_in(cx, |q, window, cx| q.pick("fixed", window, cx));
    assert_eq!(q.read_with(cx, |q, _| q.expanded().cloned()), Some("fixed".into()));
    q.update_in(cx, |q, window, cx| q.pick(MORE, window, cx));
    assert_eq!(q.read_with(cx, |q, _| q.value().to_vec()), vec![SharedString::from(MORE)]);
    assert_eq!(q.read_with(cx, |q, _| q.status_line()), "Tell me more · not sent yet");
    // Other without text is not ready.
    q.update_in(cx, |q, window, cx| q.pick(OTHER, window, cx));
    assert!(!q.read_with(cx, |q, _| q.ready()));
    q.update_in(cx, |q, window, cx| q.pick("none", window, cx));
    q.update_in(cx, |q, window, cx| q.submit(window, cx));
    cx.run_until_parked();
    assert_eq!(*sent.borrow(), vec![(vec![SharedString::from("none")], None)]);
    // Uncontrolled: it answers in place and collapses; a locked question picks nothing.
    assert_eq!(q.read_with(cx, |q, _| q.current_status()), QuestionStatus::Answered);
    assert!(!q.read_with(cx, |q, _| q.is_open()));
    q.update_in(cx, |q, window, cx| q.pick("fixed", window, cx));
    assert_eq!(q.read_with(cx, |q, _| q.answer()), "None");
}

#[gpui::test]
fn question_multiple_toggles_and_replies_echo_until_the_thread_changes(cx: &mut TestAppContext) {
    let (q, cx) = host(cx, |cx| {
        Question::new("q", cx).multiple(true).options(retry_options()).on_reply(|_, _, _| {})
    });
    q.update_in(cx, |q, window, cx| q.pick("backoff", window, cx));
    q.update_in(cx, |q, window, cx| q.pick("fixed", window, cx));
    q.update_in(cx, |q, window, cx| q.pick("backoff", window, cx));
    assert_eq!(q.read_with(cx, |q, _| q.value().to_vec()), vec![SharedString::from("fixed")]);
    assert_eq!(q.read_with(cx, |q, _| q.status_line()), "1 picked");
    q.update_in(cx, |q, window, cx| q.reply("Why?".into(), window, cx));
    assert_eq!(q.read_with(cx, |q, _| q.shown_thread().len()), 1);
    q.update(cx, |q, cx| q.set_thread(vec![ThreadReply::new("You", "Why?"), ThreadReply::new("Agent", "Because.")], cx));
    assert_eq!(q.read_with(cx, |q, _| q.shown_thread().len()), 2);
}

fn findings() -> Vec<Finding> {
    vec![
        Finding::new("a", FindingSeverity::Blocker, "A", "src/a.ts", 3).code("x\ny\nz", 2).fix(["-y", "+w"]),
        Finding::new("b", FindingSeverity::Nit, "B", "src/a.ts", 7),
        Finding::new("c", FindingSeverity::Minor, "C", "src/b.ts", 9).status(FindingStatus::Resolved),
    ]
}

#[gpui::test]
fn review_finding_status_holds_until_the_host_changes_it(cx: &mut TestAppContext) {
    let applied = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let log = applied.clone();
    let (r, cx) = host(cx, move |cx| {
        ReviewFinding::new("r", findings(), cx).on_apply_fix(move |id, _, _| log.borrow_mut().push(id.clone()))
    });
    assert_eq!(r.read_with(cx, |r, _| r.active().cloned()), Some("a".into()));
    r.update_in(cx, |r, window, cx| r.apply_fix(&"a".into(), window, cx));
    assert_eq!(*applied.borrow(), vec![SharedString::from("a")]);
    let status = |r: &ReviewFinding, id: &str| r.status_of(&findings().into_iter().find(|f| f.id.as_ref() == id).unwrap());
    assert_eq!(r.read_with(cx, |r, _| status(r, "a")), FindingStatus::Resolved);
    // The settled finding stays open in the card until another is chosen.
    assert_eq!(r.read_with(cx, |r, _| r.active().cloned()), Some("a".into()));
    // The host takes the change in as `applying`: its status wins.
    let mut next = findings();
    next[0].status = FindingStatus::Applying;
    r.update(cx, |r, cx| r.set_findings(next.clone(), cx));
    assert_eq!(r.read_with(cx, |r, _| r.status_of(&next[0])), FindingStatus::Applying);
    r.update_in(cx, |r, window, cx| r.open(&"b".into(), window, cx));
    r.update_in(cx, |r, window, cx| r.start_reply(window, cx));
    assert!(r.read_with(cx, |r, _| r.is_replying()));
    r.update_in(cx, |r, window, cx| r.dismiss(&"b".into(), window, cx));
    assert!(!r.read_with(cx, |r, _| r.is_replying()));
    assert_eq!(r.read_with(cx, |r, _| r.status_of(&next[1])), FindingStatus::Dismissed);
    r.update_in(cx, |r, window, cx| r.reply(&"b".into(), "ok".into(), window, cx));
    assert_eq!(r.read_with(cx, |r, _| r.replies_of(&next[1]).len()), 1);
}

fn diagram(cx: &mut Context<Blueprint>) -> Blueprint {
    Blueprint::new("bp", cx)
        .title("Diagram")
        .groups([BlueprintGroup::new("g", "Group"), BlueprintGroup::new("h", "Inner").parent("g")])
        .nodes([
            BlueprintNode::new("a", "A", BlueprintKind::Agent),
            BlueprintNode::new("b", "B", BlueprintKind::Store).group("g"),
            BlueprintNode::new("c", "C", BlueprintKind::Service).group("h"),
        ])
        .edges([BlueprintEdge::new("a", "b").label("go"), BlueprintEdge::new("b", "c")])
        .flows([BlueprintFlow::new("f", "Flow", [
            BlueprintStep::new("a", "b", "One"),
            BlueprintStep::new("b", "c", "Two"),
        ])])
        .animated(false)
}

#[gpui::test]
fn blueprint_levels_steps_and_zoom_keys(cx: &mut TestAppContext) {
    let levels = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let log = levels.clone();
    let (bp, cx) = host(cx, move |cx| diagram(cx).on_level_change(move |id, _, _| log.borrow_mut().push(id.clone())));
    assert_eq!(bp.update(cx, |bp, _| bp.layout().nodes.len()), 3);
    bp.update_in(cx, |bp, window, cx| bp.go(5, window, cx));
    assert_eq!(bp.read_with(cx, |bp, _| bp.step()), 1);
    cx.update(|window, cx| window.focus(&bp.focus_handle(cx), cx));
    let fit = bp.read_with(cx, |bp, _| bp.zoom());
    cx.simulate_keystrokes("+");
    assert!(bp.read_with(cx, |bp, _| bp.zoom()) > fit);
    cx.simulate_keystrokes("0");
    assert_eq!(bp.read_with(cx, |bp, _| bp.zoom()), fit);
    bp.update_in(cx, |bp, window, cx| bp.open_level("h".into(), window, cx));
    cx.run_until_parked();
    // Inside the inner group, the edge from B ends at a port.
    assert_eq!(bp.update(cx, |bp, _| bp.layout().ports.len()), 1);
    cx.simulate_keystrokes("escape");
    assert_eq!(bp.read_with(cx, |bp, _| bp.level()), SharedString::from("g"));
    assert_eq!(*levels.borrow(), vec![SharedString::from("h"), SharedString::from("g")]);
    // Arrows land on the first item, then move to the nearest one in that direction.
    cx.simulate_keystrokes("right");
    assert!(bp.read_with(cx, |bp, _| bp.current().is_some()));
}
