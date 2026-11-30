//! Shared AI data types (web `ai/types.ts`, `ai/format.ts`, `ai/safeUrl.ts`, `lib/stepStatus.ts`). The web's
//! `isSafeUrl` is `horizon_core::url::is_openable_url` here, stricter: no relative URLs (nothing to resolve them
//! against).
//!
//! The agents crate builds on these: `ToolRunData` (ChatMessage, ToolRun, ToolRunGroup), `PlanItem` (PlanChecklist),
//! `SessionItem` (SessionList), `AgentState` (AgentStatus, SessionList).

use gpui::SharedString;
use horizon_core::components::{FileKind, file_kind_from_name};
use std::path::PathBuf;

pub use horizon_text::is_external_url;

/// An agent's condition (web `AgentState`). Labels follow ruling R95: `acting` reads "Working".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AgentState {
    #[default]
    Idle,
    Thinking,
    Acting,
    Waiting,
    Error,
    Done,
}

impl AgentState {
    /// Web `AGENT_STATE_TEXT`.
    pub fn label(self) -> &'static str {
        match self {
            AgentState::Idle => "Idle",
            AgentState::Thinking => "Thinking",
            AgentState::Acting => "Working",
            AgentState::Waiting => "Waiting for you",
            AgentState::Error => "Error",
            AgentState::Done => "Done",
        }
    }

    /// The agent is working (thinking or acting): live looks (AI shimmer, ring) apply.
    pub fn is_live(self) -> bool {
        matches!(self, AgentState::Thinking | AgentState::Acting)
    }
}

/// Outcome of a tool call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToolRunStatus {
    #[default]
    Pending,
    Running,
    Success,
    Error,
    Denied,
}

/// How a tool call's `result` is shown (web `resultKind`, default `text`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResultKind {
    #[default]
    Text,
    Code,
    Diff,
    Json,
}

/// One tool invocation an agent made (web `ToolRunData`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolRunData {
    pub id: SharedString,
    /// e.g. "read_file", "edit_file", "bash", "search".
    pub tool: SharedString,
    /// Human label, e.g. "Read InvoiceService.kt".
    pub title: Option<SharedString>,
    /// Arguments in insertion order; values already formatted as the web shows them (`String(v)` / JSON).
    pub args: Vec<(SharedString, SharedString)>,
    pub result: Option<SharedString>,
    pub result_kind: ResultKind,
    pub status: ToolRunStatus,
    pub duration_ms: Option<u64>,
    pub error: Option<SharedString>,
}

impl ToolRunData {
    pub fn new(id: impl Into<SharedString>, tool: impl Into<SharedString>, status: ToolRunStatus) -> Self {
        Self { id: id.into(), tool: tool.into(), status, ..Default::default() }
    }
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn arg(mut self, key: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        self.args.push((key.into(), value.into()));
        self
    }
    pub fn result(mut self, result: impl Into<SharedString>, kind: ResultKind) -> Self {
        self.result = Some(result.into());
        self.result_kind = kind;
        self
    }
    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }
    /// The visible label: `title`, else the tool name.
    pub fn label(&self) -> SharedString {
        self.title.clone().unwrap_or_else(|| self.tool.clone())
    }
}

/// Status of a plan step (web `PlanItem.status`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlanStatus {
    #[default]
    Pending,
    Active,
    Done,
    Skipped,
    Failed,
}

/// One step of an agent's plan; `children` nest one level of sub-steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanItem {
    pub id: SharedString,
    pub label: SharedString,
    pub status: PlanStatus,
    pub detail: Option<SharedString>,
    pub children: Vec<PlanItem>,
}

impl PlanItem {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, status: PlanStatus) -> Self {
        Self { id: id.into(), label: label.into(), status, ..Default::default() }
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
    pub fn children(mut self, children: impl IntoIterator<Item = PlanItem>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// Lines added and removed by a session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Changes {
    pub added: u32,
    pub removed: u32,
}

/// One agent session in a SessionList.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionItem {
    pub id: SharedString,
    pub title: SharedString,
    pub status: AgentState,
    /// Relative time as shown ("now", "2m", "Yesterday").
    pub updated: SharedString,
    pub branch: Option<SharedString>,
    pub changes: Option<Changes>,
    pub unread: bool,
}

impl SessionItem {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status: AgentState,
        updated: impl Into<SharedString>,
    ) -> Self {
        Self { id: id.into(), title: title.into(), status, updated: updated.into(), ..Default::default() }
    }
    pub fn branch(mut self, branch: impl Into<SharedString>) -> Self {
        self.branch = Some(branch.into());
        self
    }
    pub fn changes(mut self, added: u32, removed: u32) -> Self {
        self.changes = Some(Changes { added, removed });
        self
    }
    pub fn unread(mut self, unread: bool) -> Self {
        self.unread = unread;
        self
    }
}

/// Status of a step (Timeline, ProgressSteps, ThoughtTrace): web `STEP_STATUS_TEXT`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepState {
    Done,
    Active,
    #[default]
    Pending,
    Error,
}

impl StepState {
    pub fn label(self) -> &'static str {
        match self {
            StepState::Done => "Completed",
            StepState::Active => "In progress",
            StepState::Pending => "Pending",
            StepState::Error => "Failed",
        }
    }
}

/// A file attached to a prompt or a user turn (web `Attachment`).
///
/// `id` keys the chip (removal, focus) and must be unique among a composer's attachments. Files the user picks with
/// the composer's attach button get an opaque id (`picked-file-1`, …) and their absolute local path in `path`. The
/// path holds the user's home directory and folder layout: read the file through it, but do not forward it (or log
/// it) to a remote model or service; send `name` and the file's content instead.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attachment {
    pub id: SharedString,
    pub name: SharedString,
    /// Default: from the name (`file_kind_from_name`).
    pub kind: Option<FileKind>,
    /// Shown when `tokens` is not set ("12 KB").
    pub size: Option<SharedString>,
    pub tokens: Option<u64>,
    /// The local file (absolute) of an attachment picked from disk; `None` for mentions and host-made attachments.
    /// Private to this machine: never forward it to a remote service.
    pub path: Option<PathBuf>,
}

impl Attachment {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self { id: id.into(), name: name.into(), ..Default::default() }
    }
    pub fn kind(mut self, kind: FileKind) -> Self {
        self.kind = Some(kind);
        self
    }
    pub fn size(mut self, size: impl Into<SharedString>) -> Self {
        self.size = Some(size.into());
        self
    }
    pub fn tokens(mut self, tokens: u64) -> Self {
        self.tokens = Some(tokens);
        self
    }
    /// The local file behind the attachment (the `path` field: never forward it to a remote service).
    pub fn path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }
    /// `kind`, else the kind of the file name.
    pub fn file_kind(&self) -> FileKind {
        self.kind.unwrap_or_else(|| file_kind_from_name(&self.name))
    }
}

/// A cited source (web `AnswerSource` / `ThoughtSource`): a link when `url` passes `horizon_core::url`'s allowlist,
/// plain text otherwise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    /// Citation number shown in StreamedAnswer chips ("1"); unused by ThoughtTrace.
    pub id: SharedString,
    pub title: SharedString,
    pub url: Option<SharedString>,
}

impl Source {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into(), url: None }
    }
    pub fn url(mut self, url: impl Into<SharedString>) -> Self {
        self.url = Some(url.into());
        self
    }
}

/// Status of a ThoughtTrace step (web `ThoughtStep.status`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThoughtStatus {
    #[default]
    Pending,
    Active,
    Done,
}

/// One ThoughtTrace step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThoughtStep {
    pub id: SharedString,
    pub label: SharedString,
    pub detail: Option<SharedString>,
    pub status: ThoughtStatus,
}

impl ThoughtStep {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, status: ThoughtStatus) -> Self {
        Self { id: id.into(), label: label.into(), detail: None, status }
    }
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// What a ThoughtTrace shows (web `variant`, default `steps`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThoughtVariant {
    #[default]
    Steps,
    Reasoning,
    Search,
    Coding,
}

/// The content of a ThoughtTrace (web `ThoughtTraceProps` minus the behaviour props), so a message can carry it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThoughtTraceData {
    pub variant: ThoughtVariant,
    pub steps: Vec<ThoughtStep>,
    pub reasoning: Option<SharedString>,
    pub sources: Vec<Source>,
    /// The `coding` variant's code.
    pub code: Option<SharedString>,
    /// Marks the trace settled ("Thought for 8s"); for `steps`, all steps done also settles it.
    pub elapsed_ms: Option<u64>,
}

impl ThoughtTraceData {
    pub fn steps(steps: impl IntoIterator<Item = ThoughtStep>) -> Self {
        Self { variant: ThoughtVariant::Steps, steps: steps.into_iter().collect(), ..Default::default() }
    }
    pub fn reasoning(text: impl Into<SharedString>) -> Self {
        Self { variant: ThoughtVariant::Reasoning, reasoning: Some(text.into()), ..Default::default() }
    }
    pub fn search(sources: impl IntoIterator<Item = Source>) -> Self {
        Self { variant: ThoughtVariant::Search, sources: sources.into_iter().collect(), ..Default::default() }
    }
    pub fn coding(code: impl Into<SharedString>) -> Self {
        Self { variant: ThoughtVariant::Coding, code: Some(code.into()), ..Default::default() }
    }
    pub fn elapsed_ms(mut self, ms: u64) -> Self {
        self.elapsed_ms = Some(ms);
        self
    }
}

/// Who wrote a chat turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatRole {
    User,
    #[default]
    Assistant,
    System,
    Tool,
}

/// One chat turn (web `ChatMessageData`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatMessageData {
    pub id: SharedString,
    pub role: ChatRole,
    /// Markdown for assistant messages; plain text for user messages.
    pub content: Option<SharedString>,
    /// The host is still receiving text: caret and tail fade.
    pub streaming: bool,
    /// Assistant only, rendered above the content.
    pub thinking: Option<ThoughtTraceData>,
    /// Rendered between thinking and content.
    pub tool_calls: Vec<ToolRunData>,
    pub attachments: Vec<Attachment>,
    pub created_at: Option<SharedString>,
    pub model: Option<SharedString>,
    pub error: Option<SharedString>,
}

impl ChatMessageData {
    pub fn new(id: impl Into<SharedString>, role: ChatRole) -> Self {
        Self { id: id.into(), role, ..Default::default() }
    }
    pub fn user(id: impl Into<SharedString>, content: impl Into<SharedString>) -> Self {
        Self::new(id, ChatRole::User).content(content)
    }
    pub fn assistant(id: impl Into<SharedString>) -> Self {
        Self::new(id, ChatRole::Assistant)
    }
    pub fn system(id: impl Into<SharedString>, content: impl Into<SharedString>) -> Self {
        Self::new(id, ChatRole::System).content(content)
    }
    pub fn content(mut self, content: impl Into<SharedString>) -> Self {
        self.content = Some(content.into());
        self
    }
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }
    pub fn thinking(mut self, thinking: ThoughtTraceData) -> Self {
        self.thinking = Some(thinking);
        self
    }
    pub fn tool_calls(mut self, calls: impl IntoIterator<Item = ToolRunData>) -> Self {
        self.tool_calls = calls.into_iter().collect();
        self
    }
    pub fn attachments(mut self, attachments: impl IntoIterator<Item = Attachment>) -> Self {
        self.attachments = attachments.into_iter().collect();
        self
    }
    pub fn created_at(mut self, at: impl Into<SharedString>) -> Self {
        self.created_at = Some(at.into());
        self
    }
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }
}

/// Compact token counts (web `formatTokens`): 840, 1.2k, 84.2k, 200k, 1.24M.
pub fn format_tokens(n: f64) -> String {
    if n.abs() < 1000. {
        return format!("{}", js_round(n));
    }
    let k = round_to(n / 1000., 1);
    if k.abs() < 1000. {
        return format!("{}k", trim_number(k));
    }
    format!("{}M", trim_number(round_to(n / 1_000_000., 2)))
}

/// JS `Math.round`: halves round up (towards +∞).
fn js_round(n: f64) -> i64 {
    (n + 0.5).floor() as i64
}

/// JS `+x.toFixed(d)`.
fn round_to(n: f64, digits: i32) -> f64 {
    let s = format!("{:.*}", digits as usize, n);
    s.parse().unwrap_or(n)
}

/// JS number to string for short decimals: `1.0` → "1", `1.20` → "1.2".
fn trim_number(n: f64) -> String {
    let s = format!("{n}");
    if s == "-0" { "0".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens() {
        assert_eq!(format_tokens(840.), "840");
        assert_eq!(format_tokens(1200.), "1.2k");
        assert_eq!(format_tokens(1850.), "1.9k");
        assert_eq!(format_tokens(84_200.), "84.2k");
        assert_eq!(format_tokens(200_000.), "200k");
        assert_eq!(format_tokens(1_240_000.), "1.24M");
        assert_eq!(format_tokens(999_960.), "1M");
        assert_eq!(format_tokens(0.), "0");
    }
}
