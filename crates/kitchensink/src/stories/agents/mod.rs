//! Fidelity stories for `horizon-agents` (cargo feature `agents`). Owned by the agents slice; see `crate::registry`.
//! Web previews: `.design-sync/previews/{AgentLiveView,AgentStatus,Blueprint,DecisionCard,DiffReview,InsightCarousel,
//! ParameterPanel,PermissionPrompt,PlanChecklist,Question,ReviewFinding,SessionList,ToolRun,ToolRunGroup,
//! WorkflowGraph}.tsx`.
//! Stories the web wraps in `HorizonProvider reducedMotion` render with `animated(false)` (resting frames).
//! `DarkTheme` stories paint the dark canvas themselves, as the web ones do; compare them in dark only.

pub mod fixtures;

use crate::registry::{Story, element_fn};
use fixtures::*;
use gpui::{AppContext, Div, ParentElement, Styled, div, px};
use horizon_agents::prelude::*;
use horizon_chat::{AgentState, ResultKind, ToolRunData, ToolRunStatus};
use horizon_core::prelude::*;

/// Web `box`: `padding: 16`.
fn boxed() -> Div {
    div().flex().flex_col().p(px(16.))
}

/// Web `col`: a column with `gap` and `padding: 16`.
fn col(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap)).p(px(16.))
}

macro_rules! story {
    ($name:ident, $comp:literal, $story:literal, $w:literal, $h:literal, $build:expr) => {
        pub const $name: Story = Story { component: $comp, story: $story, width: $w, height: $h, build: $build };
    };
}

// ---------------------------------------------------------------------------------------------------------------
// AgentStatus

const STATUS_ROWS: [(AgentState, u64, Option<&str>); 6] = [
    (AgentState::Idle, 0, None),
    (AgentState::Thinking, 13000, Some("Reading InvoiceService.kt")),
    (AgentState::Acting, 41000, Some("Editing InvoiceService.kt")),
    (AgentState::Waiting, 52000, Some("Approve the edit to InvoiceService.kt")),
    (AgentState::Error, 65000, Some("Test run failed: MissingRateException")),
    (AgentState::Done, 78000, Some("Edited 2 files")),
];

fn status_row(state: AgentState, ms: u64, detail: Option<&'static str>) -> AgentStatus {
    let s = AgentStatus::new(state.label(), state).name("Apollo").model("apollo-deep").elapsed_ms(ms).animated(false);
    match detail {
        Some(d) => s.detail(d),
        None => s,
    }
}

story!(AGENT_STATUS_STATES, "AgentStatus", "States", 340., 304., |_, _| {
    element_fn(|_, _| col(14.).children(STATUS_ROWS.map(|(s, ms, d)| status_row(s, ms, d))))
});

story!(AGENT_STATUS_COMPACT, "AgentStatus", "Compact", 477., 216., |_, _| {
    element_fn(|_, _| {
        col(8.).children(STATUS_ROWS.map(|(state, ms, d)| {
            let live = matches!(state, AgentState::Thinking | AgentState::Acting | AgentState::Waiting);
            let s = AgentStatus::new(state.label(), state).compact(true).name("Apollo").elapsed_ms(ms).animated(false);
            match d.filter(|_| live) {
                Some(d) => s.detail(d),
                None => s,
            }
        }))
    })
});

story!(AGENT_STATUS_MODEL_TIERS, "AgentStatus", "ModelTiers", 324., 162., |_, _| {
    element_fn(|_, _| {
        col(14.)
            .child(
                AgentStatus::new("fast", AgentState::Done)
                    .name("Apollo")
                    .model("apollo-fast")
                    .elapsed_ms(4000)
                    .detail("Answered a question about RateTable")
                    .animated(false),
            )
            .child(
                AgentStatus::new("balanced", AgentState::Acting)
                    .name("Apollo")
                    .model("apollo-balanced")
                    .elapsed_ms(27000)
                    .detail("Writing InvoiceServiceTest.kt")
                    .animated(false),
            )
            .child(
                AgentStatus::new("deep", AgentState::Thinking)
                    .name("Apollo")
                    .model("apollo-deep")
                    .elapsed_ms(96000)
                    .detail("Planning the ledger export refactor")
                    .animated(false),
            )
    })
});

story!(AGENT_STATUS_DARK, "AgentStatus", "DarkTheme", 340., 258., |_, _| {
    element_fn(|_, cx| {
        col(14.).bg(cx.theme().color.canvas).children(STATUS_ROWS[1..6].iter().map(|&(s, ms, d)| status_row(s, ms, d)))
    })
});

// ---------------------------------------------------------------------------------------------------------------
// AgentLiveView

fn frame(id: &'static str, url: &'static str) -> MockBrowser {
    MockBrowser::new(id, url).animated(false)
}

story!(LIVE_ACTING, "AgentLiveView", "Acting", 566., 406., |_, _| {
    element_fn(|_, _| {
        boxed().child(
            AgentLiveView::new("live")
                .agent_name("Apollo")
                .task("Updating billing dashboard")
                .log(demo_live_log())
                .progress(45.)
                .animated(false)
                .on_pause(|_, _, _| {})
                .on_stop(|_, _, _| {})
                .on_take_over(|_, _, _| {}),
        )
    })
});

story!(LIVE_WAITING, "AgentLiveView", "WaitingForUser", 592., 406., |_, _| {
    element_fn(|_, _| {
        boxed().child(
            AgentLiveView::new("live")
                .agent_name("Apollo")
                .state(AgentState::Waiting)
                .task("Confirm the Pro plan price change")
                .progress(70.)
                .log(wait_log())
                .frame(frame("frame", "billing.example.test/plans/pro"))
                .animated(false)
                .on_pause(|_, _, _| {})
                .on_stop(|_, _, _| {})
                .on_take_over(|_, _, _| {}),
        )
    })
});

story!(LIVE_DONE, "AgentLiveView", "Done", 566., 406., |_, _| {
    element_fn(|_, _| {
        boxed().child(
            AgentLiveView::new("live")
                .agent_name("Apollo")
                .state(AgentState::Done)
                .task("Updated the billing dashboard")
                .progress(100.)
                .log(done_log())
                .frame(frame("frame", "billing.example.test/plans"))
                .animated(false)
                .on_take_over(|_, _, _| {}),
        )
    })
});

story!(LIVE_DARK, "AgentLiveView", "DarkTheme", 566., 430., |_, _| {
    element_fn(|_, cx| {
        boxed().pb(px(40.)).bg(cx.theme().color.canvas).child(
            AgentLiveView::new("live")
                .agent_name("Apollo")
                .task("Updating billing dashboard")
                .log(demo_live_log())
                .progress(45.)
                .animated(false)
                .on_pause(|_, _, _| {})
                .on_stop(|_, _, _| {})
                .on_take_over(|_, _, _| {}),
        )
    })
});

// ---------------------------------------------------------------------------------------------------------------
// Blueprint

/// The web demo diagram at the demo's step 3, motion off (the previews use `reducedMotion`).
fn demo_diagram(cx: &mut gpui::Context<Blueprint>) -> Blueprint {
    let (nodes, groups, edges, flows) = demo_blueprint();
    Blueprint::new("blueprint", cx)
        .title("How a reply reaches the screen")
        .nodes(nodes)
        .groups(groups)
        .edges(edges)
        .flows(flows)
        .default_step(2)
        .animated(false)
}

story!(BLUEPRINT_WIDE, "Blueprint", "Wide", 816., 556., |_, cx| {
    let bp = cx.new(demo_diagram);
    element_fn(move |_, _| boxed().child(bp.clone()))
});

story!(BLUEPRINT_OPENED, "Blueprint", "GroupOpened", 816., 562., |_, cx| {
    let bp = cx.new(|cx| demo_diagram(cx).default_level("client"));
    element_fn(move |_, _| boxed().child(bp.clone()))
});

story!(BLUEPRINT_PHONE, "Blueprint", "PhoneOneLevel", 390., 624., |_, cx| {
    let bp = cx.new(|cx| demo_diagram(cx).default_level("client"));
    element_fn(move |_, _| boxed().child(bp.clone()))
});

story!(BLUEPRINT_OWN, "Blueprint", "YourOwnDiagram", 816., 436., |_, cx| {
    let (nodes, groups, edges, flows) = release_blueprint();
    let bp = cx.new(|cx| {
        Blueprint::new("blueprint", cx)
            .title("From push to release")
            .nodes(nodes)
            .groups(groups)
            .edges(edges)
            .flows(flows)
            .default_step(1)
            .height(300.)
            .animated(false)
            .on_node_click(|_, _, _| {})
    });
    element_fn(move |_, _| boxed().child(bp.clone()))
});

story!(BLUEPRINT_DARK, "Blueprint", "DarkTheme", 816., 556., |_, cx| {
    let bp = cx.new(demo_diagram);
    element_fn(move |_, cx| boxed().bg(cx.theme().color.canvas).child(bp.clone()))
});

// ---------------------------------------------------------------------------------------------------------------
// DecisionCard

story!(DECISION_RECOMMENDED, "DecisionCard", "Recommended", 640., 390., |_, _| {
    element_fn(|_, _| {
        boxed().child(DecisionCard::new("decision", demo_decisions()).title("How should I fix the flaky test?").on_confirm(|_, _, _| {}))
    })
});

story!(DECISION_OTHER, "DecisionCard", "AnotherOptionSelected", 640., 370., |_, _| {
    element_fn(|_, _| {
        boxed().child(
            DecisionCard::new("decision", rounding_decisions())
                .title("How should invoice amounts be rounded?")
                .default_value("cents")
                .on_confirm(|_, _, _| {}),
        )
    })
});

story!(DECISION_DARK, "DecisionCard", "DarkTheme", 640., 406., |_, _| {
    element_fn(|_, cx| {
        boxed().pb(px(32.)).bg(cx.theme().color.canvas).child(
            DecisionCard::new("decision", demo_decisions()).title("How should I fix the flaky test?").on_confirm(|_, _, _| {}),
        )
    })
});

// ---------------------------------------------------------------------------------------------------------------
// DiffReview

story!(DIFF_UNIFIED, "DiffReview", "Unified", 666., 522., |_, cx| {
    let review = cx.new(|cx| DiffReview::new("diff", pending_diff(), cx).on_accept_all(|_, _| {}).on_reject_all(|_, _| {}));
    element_fn(move |_, _| boxed().child(review.clone()))
});

story!(DIFF_SPLIT, "DiffReview", "Split", 860., 542., |_, cx| {
    let review = cx.new(|cx| DiffReview::new("diff", pending_diff(), cx).default_view(DiffView::Split));
    element_fn(move |_, _| boxed().child(review.clone()))
});

story!(DIFF_STATUSES, "DiffReview", "HunkStatuses", 515., 282., |_, cx| {
    let review = cx.new(|cx| DiffReview::new("diff", reviewed_diff(), cx).on_hunk_decision(|_, _, _, _, _| {}));
    element_fn(move |_, _| boxed().child(review.clone()))
});

story!(DIFF_DARK, "DiffReview", "DarkTheme", 515., 298., |_, cx| {
    let review = cx.new(|cx| DiffReview::new("diff", reviewed_diff(), cx).on_hunk_decision(|_, _, _, _, _| {}));
    element_fn(move |_, cx| boxed().pb(px(32.)).bg(cx.theme().color.canvas).child(review.clone()))
});

// ---------------------------------------------------------------------------------------------------------------
// InsightCarousel

story!(INSIGHT_PAGE_ONE, "InsightCarousel", "PageOne", 860., 240., |_, _| {
    element_fn(|_, _| boxed().child(InsightCarousel::new("insights", demo_insights())))
});

story!(INSIGHT_PAGE_TWO, "InsightCarousel", "PageTwo", 849., 224., |_, _| {
    element_fn(|_, _| boxed().child(InsightCarousel::new("insights", billing_insights()).default_page(1)))
});

story!(INSIGHT_TWO_PER_PAGE, "InsightCarousel", "TwoPerPage", 528., 224., |_, _| {
    element_fn(|_, _| boxed().child(InsightCarousel::new("insights", billing_insights()).page_size(2)))
});

story!(INSIGHT_DARK, "InsightCarousel", "DarkTheme", 860., 256., |_, _| {
    element_fn(|_, cx| boxed().pb(px(32.)).bg(cx.theme().color.canvas).child(InsightCarousel::new("insights", demo_insights())))
});

// ---------------------------------------------------------------------------------------------------------------
// ParameterPanel

story!(PARAM_GENERATION, "ParameterPanel", "Generation", 368., 334., |_, cx| {
    let panel = cx.new(|cx| ParameterPanel::new("params", demo_param_fields(), demo_param_options(), cx).title("Generation"));
    element_fn(move |_, _| boxed().child(panel.clone()))
});

story!(PARAM_REVIEW, "ParameterPanel", "ReviewSettings", 405., 334., |_, cx| {
    let panel = cx.new(|cx| {
        ParameterPanel::new("params", review_fields(), review_options(), cx).title("Review settings").on_reset(|_, _| {})
    });
    element_fn(move |_, _| boxed().child(panel.clone()))
});

story!(PARAM_SLIDERS, "ParameterPanel", "SlidersOnly", 334., 198., |_, cx| {
    let panel = cx.new(|cx| {
        ParameterPanel::new("params", review_fields().into_iter().take(2), Vec::new(), cx).title("Sampling")
    });
    element_fn(move |_, _| boxed().child(panel.clone()))
});

story!(PARAM_DARK, "ParameterPanel", "DarkTheme", 368., 350., |_, cx| {
    let panel = cx.new(|cx| ParameterPanel::new("params", demo_param_fields(), demo_param_options(), cx).title("Generation"));
    element_fn(move |_, cx| boxed().pb(px(32.)).bg(cx.theme().color.canvas).child(panel.clone()))
});

// ---------------------------------------------------------------------------------------------------------------
// PermissionPrompt

fn default_prompt(id: &'static str, cx: &mut gpui::Context<PermissionPrompt>) -> PermissionPrompt {
    PermissionPrompt::new(id, default_action(), cx).description(DEFAULT_PERMISSION_DESCRIPTION)
}

story!(PERMISSION_PENDING, "PermissionPrompt", "Pending", 560., 274., |_, cx| {
    let prompt = cx.new(|cx| default_prompt("permission", cx));
    element_fn(move |_, _| boxed().child(prompt.clone()))
});

story!(PERMISSION_DENIAL_NOTE, "PermissionPrompt", "DenialNote", 560., 312., |_, cx| {
    let prompt = cx.new(|cx| default_prompt("permission", cx).default_note_open(true));
    element_fn(move |_, _| boxed().child(prompt.clone()))
});

story!(PERMISSION_HIGH_RISK, "PermissionPrompt", "HighRisk", 435., 256., |_, cx| {
    let prompt = cx.new(|cx| {
        PermissionPrompt::new(
            "permission",
            PermissionAction::new("bash", "Discard local edits")
                .command("git reset --hard HEAD")
                .files(["billing/InvoiceService.kt", "billing/RateTable.kt"])
                .risk(Risk::High),
            cx,
        )
        .title("Apollo wants to reset the working tree")
        .description("Uncommitted changes in billing/ will be discarded.")
    });
    element_fn(move |_, _| boxed().child(prompt.clone()))
});

story!(PERMISSION_DECIDED, "PermissionPrompt", "Decided", 552., 236., |_, cx| {
    let once = cx.new(|cx| default_prompt("once", cx).decided(PermissionDecision::AllowOnce, None));
    let always = cx.new(|cx| default_prompt("always", cx).decided(PermissionDecision::AllowAlways, None));
    let deny =
        cx.new(|cx| default_prompt("deny", cx).decided(PermissionDecision::Deny, Some("Run only the unit tests".into())));
    element_fn(move |_, _| col(12.).child(once.clone()).child(always.clone()).child(deny.clone()))
});

story!(PERMISSION_DARK, "PermissionPrompt", "DarkTheme", 560., 290., |_, cx| {
    let prompt = cx.new(|cx| default_prompt("permission", cx));
    element_fn(move |_, cx| boxed().pb(px(32.)).bg(cx.theme().color.canvas).child(prompt.clone()))
});

/// A command longer than the tray: it wraps inside the well and the tray grows.
fn long_command_prompt(cx: &mut gpui::Context<PermissionPrompt>) -> PermissionPrompt {
    PermissionPrompt::new(
        "permission",
        PermissionAction::new("bash", "Deploy checkout-api to the canary")
            .command(r##"hz deploy checkout-api@2.14.1 --canary 5 --region eu-west-1 --wait-for-healthy --notify #deploys --reason "rate-table fix""##)
            .risk(Risk::Medium),
        cx,
    )
    .title("Apollo wants to deploy checkout-api")
    .description("A 5% canary in eu-west-1; it waits for health checks before it reports back.")
}

story!(PERMISSION_LONG_COMMAND, "PermissionPrompt", "LongCommand", 560., 244., |_, cx| {
    let prompt = cx.new(long_command_prompt);
    element_fn(move |_, _| boxed().child(prompt.clone()))
});

// ---------------------------------------------------------------------------------------------------------------
// PlanChecklist

story!(PLAN_LIST, "PlanChecklist", "List", 375., 242., |_, _| {
    element_fn(|_, _| boxed().child(PlanChecklist::new("plan", demo_plan()).animated(false)))
});

story!(PLAN_EVERY_STATUS, "PlanChecklist", "EveryStatus", 241., 300., |_, _| {
    element_fn(|_, _| {
        boxed().child(PlanChecklist::new("plan", plan_states()).title("Refactor plan").on_toggle(|_, _, _| {}).animated(false))
    })
});

story!(PLAN_CAPSULES, "PlanChecklist", "Capsules", 520., 201., |_, _| {
    element_fn(|_, _| boxed().child(PlanChecklist::new("plan", demo_plan()).variant(PlanVariant::Capsules).animated(false)))
});

story!(PLAN_CAPSULES_EVERY, "PlanChecklist", "CapsulesEveryStatus", 520., 133., |_, _| {
    element_fn(|_, _| {
        boxed().child(
            PlanChecklist::new("plan", plan_states().into_iter().filter(|i| i.children.is_empty()))
                .variant(PlanVariant::Capsules)
                .title("Refactor plan")
                .animated(false),
        )
    })
});

story!(PLAN_DARK, "PlanChecklist", "DarkTheme", 375., 242., |_, _| {
    element_fn(|_, cx| boxed().bg(cx.theme().color.canvas).child(PlanChecklist::new("plan", demo_plan()).animated(false)))
});

// ---------------------------------------------------------------------------------------------------------------
// Question

/// The web demo question (`Question` with no props): one answer, Other, Tell me more, the thread and its reply field.
fn demo_question(cx: &mut gpui::Context<Question>) -> Question {
    Question::new("question", cx)
        .title(DEMO_QUESTION_TITLE)
        .description(DEMO_QUESTION_DESCRIPTION)
        .options(demo_question_options())
        .allow_other(true)
        .allow_more(true)
        .default_value(["backoff"])
        .thread(demo_question_thread())
        .on_reply(|_, _, _| {})
}

story!(QUESTION_ONE, "Question", "OneAnswer", 752., 666., |_, cx| {
    let q = cx.new(demo_question);
    element_fn(move |_, _| boxed().child(q.clone()))
});

story!(QUESTION_SEVERAL, "Question", "SeveralAnswers", 752., 310., |_, cx| {
    let q = cx.new(|cx| {
        Question::new("question", cx)
            .multiple(true)
            .title("Which platforms get the fix first?")
            .description("Recommend web and Android: 80 % of checkouts. Pick any.")
            .options(platform_options())
            .default_value(["web", "android"])
            .on_submit(|_, _, _, _| {})
    });
    element_fn(move |_, _| boxed().child(q.clone()))
});

story!(QUESTION_ANSWERED, "Question", "Answered", 752., 100., |_, cx| {
    let q = cx.new(|cx| {
        Question::new("question", cx)
            .title("Ship the fix behind a feature flag?")
            .options(flag_options())
            .default_value(["ship"])
            .status(QuestionStatus::Answered)
            .thread([ThreadReply::new("You", "Ship it.")])
    });
    element_fn(move |_, _| boxed().child(q.clone()))
});

story!(QUESTION_SENDING, "Question", "Sending", 752., 244., |_, cx| {
    let q = cx.new(|cx| {
        Question::new("question", cx)
            .title("Ship the fix behind a feature flag?")
            .options(flag_options())
            .default_value(["flag"])
            .status(QuestionStatus::Sending)
    });
    element_fn(move |_, _| boxed().child(q.clone()))
});

/// Web `TellMeMore`: Tell me more picked, its field open with the user's question; Send reads Ask.
fn tell_me_more(cx: &mut gpui::Context<Question>) -> Question {
    Question::new("question", cx)
        .title("Where should notes live?")
        .description("Recommend SQLite: search stays fast past a few thousand notes.")
        .options([QuestionOption::new("sqlite", "SQLite").recommended(true), QuestionOption::new("json", "JSON files")])
        .allow_more(true)
        .default_value(["more"])
        .default_more_text("How much slower is search with JSON files at 5,000 notes?")
        .more_placeholder("What should the agent explain?")
        .on_submit(|_, _, _, _| {})
}

story!(QUESTION_TELL_ME_MORE, "Question", "TellMeMore", 752., 330., |_, cx| {
    let q = cx.new(tell_me_more);
    element_fn(move |_, _| boxed().child(q.clone()))
});

story!(QUESTION_PHONE, "Question", "Phone", 390., 852., |_, cx| {
    let q = cx.new(demo_question);
    element_fn(move |_, _| boxed().child(q.clone()))
});

story!(QUESTION_DARK, "Question", "DarkTheme", 752., 666., |_, cx| {
    let q = cx.new(demo_question);
    element_fn(move |_, cx| boxed().bg(cx.theme().color.canvas).child(q.clone()))
});

// ---------------------------------------------------------------------------------------------------------------
// ReviewFinding

fn demo_review(cx: &mut gpui::Context<ReviewFinding>) -> ReviewFinding {
    ReviewFinding::new("findings", demo_findings(), cx)
        .apply_hint("Apply commits the fix to this branch")
        .on_apply_fix(|_, _, _| {})
        .on_reply(|_, _, _, _| {})
        .on_dismiss(|_, _, _| {})
        .on_reopen(|_, _, _| {})
}

story!(FINDING_BLOCKER, "ReviewFinding", "Blocker", 752., 971., |_, cx| {
    let r = cx.new(demo_review);
    element_fn(move |_, _| boxed().child(r.clone()))
});

story!(FINDING_APPLYING, "ReviewFinding", "ApplyingFix", 752., 513., |_, cx| {
    let r = cx.new(|cx| ReviewFinding::new("findings", sql_findings(), cx).apply_hint("Apply commits the fix to this branch"));
    element_fn(move |_, _| boxed().child(r.clone()))
});

story!(FINDING_PHONE, "ReviewFinding", "Phone", 390., 1031., |_, cx| {
    let r = cx.new(demo_review);
    element_fn(move |_, _| boxed().child(r.clone()))
});

story!(FINDING_DARK, "ReviewFinding", "DarkTheme", 752., 971., |_, cx| {
    let r = cx.new(demo_review);
    element_fn(move |_, cx| boxed().bg(cx.theme().color.canvas).child(r.clone()))
});

// ---------------------------------------------------------------------------------------------------------------
// SessionList

/// Web `rounded-hz-card bg-hz-panel p-2`.
fn panel(cx: &gpui::App) -> Div {
    let theme = cx.theme();
    div().rounded(px(theme.radius.card)).bg(theme.color.panel).p(px(8.))
}

story!(SESSION_SELECTED, "SessionList", "Selected", 346., 364., |_, cx| {
    let list = cx.new(|cx| SessionList::new("sessions", sessions(), cx).default_value("s1").on_new(|_, _| {}).animated(false));
    element_fn(move |_, cx| boxed().child(panel(cx).child(list.clone())))
});

story!(SESSION_WAITING, "SessionList", "WaitingSelected", 346., 364., |_, cx| {
    let list = cx.new(|cx| SessionList::new("sessions", sessions(), cx).default_value("s2").animated(false));
    element_fn(move |_, cx| boxed().child(panel(cx).child(list.clone())))
});

story!(SESSION_SPARSE, "SessionList", "Sparse", 307., 156., |_, cx| {
    let list = cx.new(|cx| SessionList::new("sessions", sparse_sessions(), cx).default_value("a").animated(false));
    element_fn(move |_, cx| boxed().child(panel(cx).child(list.clone())))
});

story!(SESSION_DARK, "SessionList", "DarkTheme", 346., 364., |_, cx| {
    let list = cx.new(|cx| SessionList::new("sessions", sessions(), cx).default_value("s1").animated(false));
    element_fn(move |_, cx| boxed().bg(cx.theme().color.canvas).child(panel(cx).child(list.clone())))
});

// ---------------------------------------------------------------------------------------------------------------
// ToolRun / ToolRunGroup

fn tool_states() -> Vec<ToolRunData> {
    vec![
        ToolRunData::new("p", "search", ToolRunStatus::Pending).title("Search for defaultRate"),
        ToolRunData::new("r", "web", ToolRunStatus::Running).title("Fetch the rate table notes"),
        ToolRunData::new("s", "read_file", ToolRunStatus::Success).title("Read RateTable.kt").duration_ms(90),
        ToolRunData::new("e", "bash", ToolRunStatus::Error).title("./build test --only InvoiceServiceTest").duration_ms(5100),
        ToolRunData::new("d", "edit_file", ToolRunStatus::Denied).title("Edit LedgerExport.kt"),
    ]
}

fn expanded_call() -> ToolRunData {
    ToolRunData::new("x", "edit_file", ToolRunStatus::Success)
        .title("Edit InvoiceService.kt")
        .duration_ms(340)
        .arg("path", "billing/InvoiceService.kt")
        .arg("replacements", "1")
        .result(DEMO_EDIT_DIFF, ResultKind::Diff)
}

fn failed_call() -> ToolRunData {
    ToolRunData::new("f", "bash", ToolRunStatus::Error)
        .title("./build test --only InvoiceServiceTest")
        .duration_ms(5100)
        .arg("command", "./build test --only InvoiceServiceTest")
        .arg("cwd", "billing/")
        .error("1 test failed: missing rate throws MissingRateException")
        .result("InvoiceServiceTest\n  posts a ledger entry ........ ok\n  missing rate throws ......... FAILED", ResultKind::Text)
}

story!(TOOL_STATUSES, "ToolRun", "Statuses", 379., 236., |_, _| {
    element_fn(|_, _| col(6.).children(tool_states().into_iter().map(|c| ToolRun::new(c.id.clone(), c).animated(false))))
});

story!(TOOL_EXPANDED_DIFF, "ToolRun", "ExpandedDiff", 468., 294., |_, _| {
    element_fn(|_, _| boxed().child(ToolRun::new("x", expanded_call()).default_open(true).animated(false)))
});

story!(TOOL_EXPANDED_FAILURE, "ToolRun", "ExpandedFailure", 379., 316., |_, _| {
    element_fn(|_, _| boxed().child(ToolRun::new("f", failed_call()).default_open(true).animated(false)))
});

story!(TOOL_DARK, "ToolRun", "DarkTheme", 468., 420., |_, _| {
    element_fn(|_, cx| {
        col(6.)
            .bg(cx.theme().color.canvas)
            .children(tool_states().into_iter().skip(1).take(3).map(|c| ToolRun::new(c.id.clone(), c).animated(false)))
            .child(ToolRun::new("x", expanded_call()).default_open(true).animated(false))
    })
});

fn live_calls() -> Vec<ToolRunData> {
    vec![
        ToolRunData::new("r", "web", ToolRunStatus::Running).title("Fetch the rate table notes"),
        ToolRunData::new("s", "read_file", ToolRunStatus::Success).title("Read RateTable.kt").duration_ms(90),
        ToolRunData::new("e", "bash", ToolRunStatus::Error).title("./build test --only InvoiceServiceTest").duration_ms(5100),
    ]
}

story!(GROUP_COLLAPSED, "ToolRunGroup", "Collapsed", 162., 60., |_, _| {
    element_fn(|_, _| boxed().items_start().child(ToolRunGroup::new("group", demo_tool_calls()).animated(false)))
});

story!(GROUP_EXPANDED, "ToolRunGroup", "Expanded", 379., 188., |_, _| {
    element_fn(|_, _| boxed().child(ToolRunGroup::new("group", demo_tool_calls()).default_open(true).animated(false)))
});

story!(GROUP_IN_PROGRESS, "ToolRunGroup", "InProgress", 379., 188., |_, _| {
    element_fn(|_, _| boxed().child(ToolRunGroup::new("group", live_calls()).animated(false)))
});

story!(GROUP_DARK, "ToolRunGroup", "DarkTheme", 379., 188., |_, _| {
    element_fn(|_, cx| boxed().bg(cx.theme().color.canvas).child(ToolRunGroup::new("group", live_calls()).animated(false)))
});

// ---------------------------------------------------------------------------------------------------------------
// WorkflowGraph

fn graph(
    (nodes, edges): (Vec<FlowNode>, Vec<FlowEdge>),
    direction: FlowDirection,
    cx: &mut gpui::App,
) -> gpui::Entity<WorkflowGraph> {
    cx.new(|cx| WorkflowGraph::new("flow", nodes, edges, cx).direction(direction, cx).animated(false, cx))
}

story!(GRAPH_VERTICAL, "WorkflowGraph", "Vertical", 540., 524., |_, cx| {
    let g = graph(demo_flow(), FlowDirection::Vertical, cx);
    element_fn(move |_, _| boxed().child(g.clone()))
});

story!(GRAPH_HORIZONTAL, "WorkflowGraph", "Horizontal", 852., 244., |_, cx| {
    let g = graph(horizontal_flow(), FlowDirection::Horizontal, cx);
    element_fn(move |_, _| div().flex().flex_col().py(px(16.)).child(g.clone()))
});

story!(GRAPH_KINDS, "WorkflowGraph", "EveryKindAndStatus", 540., 648., |_, cx| {
    let (nodes, edges) = kind_flow();
    let g = cx.new(|cx| WorkflowGraph::new("flow", nodes, edges, cx).animated(false, cx).on_node_click(|_, _, _| {}));
    element_fn(move |_, _| boxed().child(g.clone()))
});

story!(GRAPH_SKIP_LANE, "WorkflowGraph", "SkipLane", 328., 608., |_, cx| {
    let g = graph(long_flow(), FlowDirection::Vertical, cx);
    element_fn(move |_, _| boxed().child(g.clone()))
});

story!(GRAPH_DARK, "WorkflowGraph", "DarkTheme", 540., 524., |_, cx| {
    let g = graph(demo_flow(), FlowDirection::Vertical, cx);
    element_fn(move |_, cx| boxed().bg(cx.theme().color.canvas).child(g.clone()))
});

pub const STORIES: &[Story] = &[
    AGENT_STATUS_STATES,
    AGENT_STATUS_COMPACT,
    AGENT_STATUS_MODEL_TIERS,
    AGENT_STATUS_DARK,
    LIVE_ACTING,
    LIVE_WAITING,
    LIVE_DONE,
    LIVE_DARK,
    BLUEPRINT_WIDE,
    BLUEPRINT_OPENED,
    BLUEPRINT_PHONE,
    BLUEPRINT_OWN,
    BLUEPRINT_DARK,
    DECISION_RECOMMENDED,
    DECISION_OTHER,
    DECISION_DARK,
    DIFF_UNIFIED,
    DIFF_SPLIT,
    DIFF_STATUSES,
    DIFF_DARK,
    INSIGHT_PAGE_ONE,
    INSIGHT_PAGE_TWO,
    INSIGHT_TWO_PER_PAGE,
    INSIGHT_DARK,
    PARAM_GENERATION,
    PARAM_REVIEW,
    PARAM_SLIDERS,
    PARAM_DARK,
    PERMISSION_PENDING,
    PERMISSION_DENIAL_NOTE,
    PERMISSION_HIGH_RISK,
    PERMISSION_DECIDED,
    PERMISSION_DARK,
    PERMISSION_LONG_COMMAND,
    PLAN_LIST,
    PLAN_EVERY_STATUS,
    PLAN_CAPSULES,
    PLAN_CAPSULES_EVERY,
    PLAN_DARK,
    QUESTION_ONE,
    QUESTION_SEVERAL,
    QUESTION_ANSWERED,
    QUESTION_SENDING,
    QUESTION_TELL_ME_MORE,
    QUESTION_PHONE,
    QUESTION_DARK,
    FINDING_BLOCKER,
    FINDING_APPLYING,
    FINDING_PHONE,
    FINDING_DARK,
    SESSION_SELECTED,
    SESSION_WAITING,
    SESSION_SPARSE,
    SESSION_DARK,
    TOOL_STATUSES,
    TOOL_EXPANDED_DIFF,
    TOOL_EXPANDED_FAILURE,
    TOOL_DARK,
    GROUP_COLLAPSED,
    GROUP_EXPANDED,
    GROUP_IN_PROGRESS,
    GROUP_DARK,
    GRAPH_VERTICAL,
    GRAPH_HORIZONTAL,
    GRAPH_KINDS,
    GRAPH_SKIP_LANE,
    GRAPH_DARK,
];
