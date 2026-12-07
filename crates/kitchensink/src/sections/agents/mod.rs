//! Gallery sections for `horizon-agents` (cargo feature `agents`). Owned by the agents slice; see `crate::registry`.
//!
//! - `agents`: every component in its realistic states. Animations (live status rings and shimmer, spinners, the
//!   LIVE dot, the mock cursor, skeletons, session dots, flowing edges) run only behind "Play animations", so the page
//!   idles at 0 frames.
//! - `big-diff`: a DiffReview of a 2,000-line diff (virtualized rows), 640 px tall.
//! - `big-sessions`: a SessionList of 300 sessions (virtualized), 640 px tall.
//! - `workflow`: a 25-node workflow (one path per edge group) and, behind Play, the demo flow animating in its own
//!   isolated view.

#[path = "../../stories/agents/fixtures.rs"]
mod fixtures;

use crate::registry::{Page, Section};
use fixtures::*;
use gpui::{App, AppContext, Context, Div, Entity, IntoElement, ParentElement, Render, StyleRefinement, Styled, Window, div, px};
use horizon_agents::prelude::*;
use horizon_chat::{AgentState, ResultKind, ToolRunData, ToolRunStatus};
use horizon_core::prelude::*;

pub const SECTIONS: &[Section] = &[
    Section { id: "agents", title: "Agents", build: agents },
    Section { id: "big-diff", title: "Big diff (2,000 lines)", build: big_diff_page },
    Section { id: "big-sessions", title: "Sessions (300)", build: big_sessions },
    Section { id: "workflow", title: "Workflow graph", build: workflow },
];

fn pair() -> Div {
    div().flex().items_start().gap(px(24.))
}

/// The page's animation switch. Stateless rows read `playing`; stateful demos are told directly.
struct Motion {
    playing: bool,
    sessions: Entity<SessionList>,
    graph: Entity<WorkflowGraph>,
    blueprint: Entity<Blueprint>,
}

impl Render for Motion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        Button::new("agents-motion", if playing { "Pause" } else { "Play animations" })
            .leading(if playing { IconName::Pause } else { IconName::Play })
            .selected(playing)
            .on_click(cx.listener(|this, _, _, cx| {
                this.playing = !this.playing;
                let playing = this.playing;
                this.sessions.update(cx, |list, cx| list.set_animated(playing, cx));
                this.graph.update(cx, |graph, cx| graph.set_animated(playing, cx));
                this.blueprint.update(cx, |bp, cx| bp.set_animated(playing, cx));
                cx.notify();
            }))
    }
}

fn agents(page: &mut Page, _window: &mut Window, cx: &mut App) {
    let sessions = cx.new(|cx| SessionList::new("gallery-sessions", sessions(), cx).default_value("s1").animated(false));
    let (nodes, edges) = demo_flow();
    let graph = cx.new(|cx| WorkflowGraph::new("gallery-flow", nodes, edges, cx).animated(false, cx));
    let blueprint = cx.new(|cx| {
        let (nodes, groups, edges, flows) = demo_blueprint();
        Blueprint::new("gallery-blueprint", cx)
            .title("How a reply reaches the screen")
            .nodes(nodes)
            .groups(groups)
            .edges(edges)
            .flows(flows)
            .default_step(2)
            .animated(false)
    });
    let motion = cx.new(|_| Motion { playing: false, sessions: sessions.clone(), graph: graph.clone(), blueprint: blueprint.clone() });
    let question = cx.new(|cx| {
        Question::new("gallery-question", cx)
            .title(DEMO_QUESTION_TITLE)
            .description(DEMO_QUESTION_DESCRIPTION)
            .options(demo_question_options())
            .allow_other(true)
            .allow_more(true)
            .default_value(["backoff"])
            .thread(demo_question_thread())
            .on_reply(|_, _, _| {})
    });
    let platforms = cx.new(|cx| {
        Question::new("gallery-platforms", cx)
            .multiple(true)
            .title("Which platforms get the fix first?")
            .description("Recommend web and Android: 80 % of checkouts. Pick any.")
            .options(platform_options())
            .default_value(["web", "android"])
    });
    let answered = cx.new(|cx| {
        Question::new("gallery-answered", cx)
            .title("Ship the fix behind a feature flag?")
            .options(flag_options())
            .default_value(["ship"])
            .status(QuestionStatus::Answered)
            .thread([ThreadReply::new("You", "Ship it.")])
    });
    let asking = cx.new(|cx| {
        Question::new("gallery-asking", cx)
            .title("Where should notes live?")
            .description("Recommend SQLite: search stays fast past a few thousand notes.")
            .options([QuestionOption::new("sqlite", "SQLite").recommended(true), QuestionOption::new("json", "JSON files")])
            .allow_more(true)
            .default_value([horizon_agents::MORE])
            .default_more_text("How much slower is search with JSON files at 5,000 notes?")
            .submit_label("Save choice")
    });
    let review = cx.new(|cx| {
        ReviewFinding::new("gallery-review", demo_findings(), cx)
            .apply_hint("Apply commits the fix to this branch")
            .on_reply(|_, _, _, _| {})
    });
    let applying =
        cx.new(|cx| ReviewFinding::new("gallery-applying", sql_findings(), cx).apply_hint("Apply commits the fix to this branch"));
    let pending = cx.new(|cx| DiffReview::new("gallery-diff", pending_diff(), cx));
    let reviewed = cx.new(|cx| DiffReview::new("gallery-reviewed", reviewed_diff(), cx).default_view(DiffView::Split));
    let params = cx.new(|cx| ParameterPanel::new("gallery-params", demo_param_fields(), demo_param_options(), cx).title("Generation"));
    let permission = cx.new(|cx| {
        PermissionPrompt::new("gallery-permission", default_action(), cx).description(DEFAULT_PERMISSION_DESCRIPTION)
    });
    let denied = cx.new(|cx| {
        PermissionPrompt::new("gallery-denied", default_action(), cx)
            .decided(PermissionDecision::Deny, Some("Run only the unit tests".into()))
    });

    page.note(
        "Every agent component in its realistic states. Hover a hunk for Accept / Reject; Tab into the session list or \
         the graph and use the arrows. Animations run only while playing.",
    );
    {
        let motion = motion.clone();
        page.row(move |_, _| div().flex().child(motion.clone()));
    }

    page.heading("AgentStatus", Some("Avatar ring, state label (AI shimmer while live), detail, elapsed time."));
    {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let playing = motion.read(cx).playing;
            let row = |state: AgentState, detail: &'static str, ms: u64| {
                AgentStatus::new(gpui::SharedString::from(format!("gallery-status-{}", state.label())), state)
                    .name("Apollo")
                    .model("apollo-deep")
                    .detail(detail)
                    .elapsed_ms(ms)
                    .animated(playing)
            };
            pair()
                .child(
                    div()
                        .w(px(340.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(row(AgentState::Thinking, "Reading InvoiceService.kt", 13000))
                        .child(row(AgentState::Acting, "Editing InvoiceService.kt", 41000))
                        .child(row(AgentState::Waiting, "Approve the edit to InvoiceService.kt", 52000)),
                )
                .child(
                    div()
                        .w(px(340.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(row(AgentState::Error, "Test run failed: MissingRateException", 65000))
                        .child(row(AgentState::Done, "Edited 2 files", 78000))
                        .child(
                            AgentStatus::new("gallery-compact", AgentState::Acting)
                                .compact(true)
                                .name("Apollo")
                                .detail("Editing InvoiceService.kt")
                                .elapsed_ms(41000)
                                .animated(playing),
                        ),
                )
        });
    }

    page.heading("AgentLiveView", Some("The agent's screen, its action log, progress, Pause / Take over / Stop."));
    {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let playing = motion.read(cx).playing;
            div().w(px(760.)).child(
                AgentLiveView::new("gallery-live")
                    .agent_name("Apollo")
                    .task("Updating billing dashboard")
                    .log(demo_live_log())
                    .progress(45.)
                    .animated(playing)
                    .on_pause(|_, _, _| {})
                    .on_stop(|_, _, _| {})
                    .on_take_over(|_, _, _| {}),
            )
        });
    }

    page.heading(
        "Blueprint",
        Some("Groups as wells, typed nodes, labelled edges and a flow to step through. Drag, ⌘ scroll, double-click a group."),
    );
    page.row(move |_, _| div().w(px(784.)).child(blueprint.clone()));

    page.heading("DecisionCard", Some("Question's single-answer rows; the recommendation is starred and starts open."));
    page.row(|_, _| {
        div().w(px(608.)).child(
            DecisionCard::new("gallery-decision", demo_decisions())
                .title("How should I fix the flaky test?")
                .on_confirm(|_, _, _| {}),
        )
    });

    page.heading("DiffReview", Some("Unified or split; decided hunks collapse to receipts."));
    page.demo("Pending, unified", move |_, _| div().w(px(760.)).child(pending.clone()));
    page.demo("Reviewed, split", move |_, _| div().w(px(760.)).child(reviewed.clone()));

    page.heading("InsightCarousel", Some("Metric cards a page at a time."));
    page.row(|_, _| div().w(px(828.)).child(InsightCarousel::new("gallery-insights", demo_insights())));

    page.heading("ParameterPanel and PermissionPrompt", Some("Sliders and switches; an approval tray that owns Esc / ⏎ / ⌘⏎."));
    page.row(move |_, _| {
        pair()
            .child(div().w(px(368.)).child(params.clone()))
            .child(div().w(px(528.)).flex().flex_col().gap(px(12.)).child(permission.clone()).child(denied.clone()))
    });

    page.heading("PlanChecklist", Some("Rows with nested steps, or capsules."));
    {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let playing = motion.read(cx).playing;
            pair()
                .child(div().w(px(343.)).child(PlanChecklist::new("gallery-plan", demo_plan()).animated(playing)))
                .child(
                    div().w(px(343.)).child(
                        PlanChecklist::new("gallery-plan-states", plan_states())
                            .title("Refactor plan")
                            .on_toggle(|_, _, _| {})
                            .animated(playing),
                    ),
                )
        });
    }
    {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let playing = motion.read(cx).playing;
            div().w(px(520.)).child(
                PlanChecklist::new("gallery-capsules", demo_plan()).variant(PlanVariant::Capsules).animated(playing),
            )
        });
    }

    page.heading("Question", Some("Compact answer rows with trade-offs, Other, Tell me more, the thread; several answers; answered."));
    page.row(move |_, _| div().w(px(720.)).child(question.clone()));
    page.row(move |_, _| div().w(px(720.)).flex().flex_col().gap(px(12.)).child(platforms.clone()).child(answered.clone()));
    page.demo("Tell me more picked: its field is open and Send reads Ask", move |_, _| div().w(px(720.)).child(asking.clone()));

    page.heading("ReviewFinding", Some("A finding card with the flagged lines, the fix as a diff, actions and replies."));
    page.row(move |_, _| div().w(px(720.)).child(review.clone()));
    page.demo("Applying a fix; a dismissed finding below", move |_, _| div().w(px(720.)).child(applying.clone()));

    page.heading("SessionList and ToolRun", Some("Virtualized session rows; tool calls as keycap rows."));
    {
        let motion = motion.clone();
        page.row(move |_, cx| {
            let playing = motion.read(cx).playing;
            let theme = cx.theme();
            pair()
                .child(
                    div()
                        .w(px(348.))
                        .rounded(px(theme.radius.card))
                        .bg(theme.color.panel)
                        .p(px(8.))
                        .child(sessions.clone()),
                )
                .child(
                    div()
                        .w(px(380.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            ToolRun::new(
                                "gallery-running",
                                ToolRunData::new("r", "web", ToolRunStatus::Running).title("Fetch the rate table notes"),
                            )
                            .animated(playing),
                        )
                        .child(ToolRunGroup::new("gallery-group", demo_tool_calls()).animated(playing))
                        .child(
                            ToolRun::new(
                                "gallery-expanded",
                                ToolRunData::new("x", "edit_file", ToolRunStatus::Success)
                                    .title("Edit InvoiceService.kt")
                                    .duration_ms(340)
                                    .arg("path", "billing/InvoiceService.kt")
                                    .arg("replacements", "1")
                                    .result(DEMO_EDIT_DIFF, ResultKind::Diff),
                            )
                            .default_open(true)
                            .animated(playing),
                        ),
                )
        });
    }

    page.heading("WorkflowGraph", Some("Layered layout; edges into the running node flow."));
    page.row(move |_, _| div().w(px(508.)).child(graph.clone()));
}

fn big_diff_page(page: &mut Page, _: &mut Window, cx: &mut App) {
    let files = big_diff(2000);
    let lines: usize = files.iter().flat_map(|f| &f.hunks).map(|h| h.lines.len()).sum();
    let review = cx.new(|cx| DiffReview::new("big-diff", files, cx).max_height(640.));
    page.note(format!(
        "{lines} lines in {} rows; only the rows in view are built. Scroll inside the review, hover hunks, accept and \
         switch to split.",
        review.read(cx).row_count()
    ));
    page.row(move |_, _| div().w(px(860.)).child(review.clone()));
}

fn big_sessions(page: &mut Page, _: &mut Window, cx: &mut App) {
    let list = cx.new(|cx| SessionList::new("big-sessions", many_sessions(300), cx).default_value("s0").max_height(640.).animated(false));
    page.note("300 sessions; only the rows in view are built. Scroll inside the list, hover rows, Tab in and use the arrows.");
    page.row(move |_, cx| {
        let theme = cx.theme();
        div().w(px(360.)).rounded(px(theme.radius.card)).bg(theme.color.panel).p(px(8.)).child(list.clone())
    });
}

/// The animated demo flow: its own small entity (cached at its size), so its frames re-render nothing else.
struct FlowDemo {
    playing: bool,
    graph: Entity<WorkflowGraph>,
}

impl Render for FlowDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playing;
        let (w, h) = {
            let layout = self.graph.read(cx).layout();
            (layout.width, layout.height)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div().flex().child(
                    Button::new("flow-motion", if playing { "Pause flow" } else { "Play flow" })
                        .leading(if playing { IconName::Pause } else { IconName::Play })
                        .selected(playing)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.playing = !this.playing;
                            let playing = this.playing;
                            this.graph.update(cx, |graph, cx| graph.set_animated(playing, cx));
                            cx.notify();
                        })),
                ),
            )
            .child(self.graph.clone().cached(StyleRefinement::default().w(px(w)).h(px(h)).flex_none()))
    }
}

fn workflow(page: &mut Page, _: &mut Window, cx: &mut App) {
    let (nodes, edges) = big_flow(6, 4);
    let node_count = nodes.len();
    let edge_count = edges.len();
    let big = cx.new(|cx| {
        WorkflowGraph::new("big-flow", nodes, edges, cx).direction(FlowDirection::Horizontal, cx).animated(false, cx)
    });
    let (nodes, edges) = kind_flow();
    let demo_graph = cx.new(|cx| WorkflowGraph::new("demo-flow", nodes, edges, cx).animated(false, cx));
    let demo = cx.new(|_| FlowDemo { playing: false, graph: demo_graph });
    page.note(format!(
        "{node_count} nodes, {edge_count} edges: plain edges are one path, flowing edges another, the dot grid a third. \
         The flow animates only in the isolated demo below, behind its Play button."
    ));
    page.heading("Flow (isolated animation)", None);
    page.row(move |_, _| demo.clone());
    page.heading("Pipeline", Some("Scrolls sideways when wider than the page; edge fades mark the clipped sides."));
    page.row(move |_, _| div().w(px(900.)).child(big.clone()));
}
