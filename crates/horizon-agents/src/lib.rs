//! HorizonUI agents: agent run, review and workflow components (web `components/ai/`): AgentStatus,
//! AgentLiveView, Blueprint, DecisionCard, DiffReview, InsightCarousel, ParameterPanel, PermissionPrompt,
//! PlanChecklist, Question, ReviewFinding, SessionList, ToolRun, ToolRunGroup, WorkflowGraph. Shared data types
//! (`ToolRunData`, `PlanItem`, `SessionItem`, `AgentState`) come from `horizon-chat`.
//!
//! Call [`init`] once at startup (after `horizon_core::infra::init`): it installs [`ToolRunGroup`] as the element
//! chat's `ChatMessage` shows for an assistant turn's tool calls.

pub mod blueprint_layout;
pub mod marks;

mod agent_live_view;
mod agent_status;
mod blueprint;
mod decision_card;
mod diff_review;
mod insight_carousel;
mod parameter_panel;
mod permission_prompt;
mod plan_checklist;
mod question;
mod review_finding;
mod session_list;
mod thread;
mod tool_run;
mod workflow_graph;

pub use agent_live_view::{AgentLiveView, LogEntry, MockBrowser};
pub use agent_status::{AgentStatus, mmss};
pub use blueprint::{
    Blueprint, BlueprintEdge, BlueprintEdgeKind, BlueprintFlow, BlueprintGroup, BlueprintKind, BlueprintNode,
    BlueprintStep,
};
pub use decision_card::{DecisionCard, DecisionOption, Effort};
pub use diff_review::{
    DiffFile, DiffHunk, DiffLine, DiffReview, DiffReviewEvent, DiffView, HunkDecision, HunkStatus, LineChange, number_lines,
    split_pairs,
};
pub use insight_carousel::{Insight, InsightCarousel};
pub use parameter_panel::{ParamValue, ParameterField, ParameterOption, ParameterPanel};
pub use permission_prompt::{PermissionAction, PermissionDecision, PermissionPrompt, Risk};
pub use plan_checklist::{PlanChecklist, PlanVariant, plan_status_text};
pub use question::{MORE, MORE_PLACEHOLDER, OTHER, Question, QuestionOption, QuestionStatus, SUBMIT_LABEL};
pub use review_finding::{Finding, FindingSeverity, FindingStatus, ReviewFinding};
pub use thread::{ReplyField, ReplyFieldEvent, ThreadReply, inline_text, thread_messages};
pub use tool_run::{ToolRun, ToolRunGroup, tool_icon, tool_status_text};
pub use workflow_graph::{
    FlowDirection, FlowEdge, FlowLayout, FlowNode, LaidEdge, NODE_H, NODE_W, NodeKind, NodeStatus, Placed, WorkflowGraph,
    layout_flow,
};
pub use session_list::{SESSION_ROW_H, SESSION_ROW_H2, SessionList, SessionListEvent};

/// Installs the agent components' app-wide hooks: `ToolRunGroup` as chat's tool-calls renderer.
pub fn init(cx: &mut gpui::App) {
    use gpui::IntoElement;
    horizon_chat::set_tool_calls_renderer(cx, |id, calls, animated, _window, _cx| {
        ToolRunGroup::new(id, calls.iter().cloned()).animated(animated).into_any_element()
    });
}

/// The public items of this crate; re-exported by `horizon::prelude`.
pub mod prelude {
    pub use crate::{
        AgentLiveView, AgentStatus, Blueprint, BlueprintEdge, BlueprintEdgeKind, BlueprintFlow, BlueprintGroup,
        BlueprintKind, BlueprintNode, BlueprintStep, DecisionCard, Finding, FindingSeverity, FindingStatus, LogEntry,
        MockBrowser, PermissionAction, PermissionDecision, PermissionPrompt, Question, QuestionOption, QuestionStatus,
        ReviewFinding, Risk, DiffFile, DiffHunk, DiffLine, DiffReview, DiffReviewEvent, DiffView, HunkDecision,
        HunkStatus, LineChange, DecisionOption, Effort, Insight, InsightCarousel, ParamValue, ParameterField,
        ParameterOption, ParameterPanel, PlanChecklist, PlanVariant, SessionList, SessionListEvent, ThreadReply,
        ToolRun, ToolRunGroup, FlowDirection, FlowEdge, FlowNode, NodeKind, NodeStatus, WorkflowGraph,
    };
}
