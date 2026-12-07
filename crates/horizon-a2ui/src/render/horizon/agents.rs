//! HorizonUI catalog renderers for the AI components: Markdown, CodeBlock, ToolRun, PlanChecklist, PermissionPrompt,
//! DiffReview, DecisionCard, AgentStatus, TokenUsage, WorkflowGraph, InsightCarousel, Blueprint, Question and
//! ReviewFinding.
//!
//! Two-way props follow the web renderer: a user decision is written to its prop (`decided` and `decidedNote`, the
//! hunk `status` inside DiffReview `files`, the DecisionCard `value`, Blueprint `flow` / `step` / `level`, Question
//! `value` / `otherText` / `moreText` / `status` / `thread`, ReviewFinding `active` and each finding's `status` and `replies`)
//! before the related action fires. Item actions carry their payload in `action.metadata.extensions.horizonui`
//! (`itemId`, `nodeId`, `fileIndex`/`hunkId`/`decision`, `findingId`, `text`). The stateful widgets
//! (PermissionPrompt, DiffReview, WorkflowGraph, Blueprint, Question, ReviewFinding) are created once per instance
//! and re-synced from the resolved props when those change; a change to a prop their builders take only at creation
//! (the prompt's action and texts, the diff's first layout, the graph's direction) builds them anew.

use std::rc::Rc;

use gpui::{AnyElement, App, AppContext, Context, Entity, IntoElement, SharedString, Window, div, px};
use horizon_agents::prelude::*;
use horizon_chat::prelude::*;
use horizon_core::prelude::*;
use horizon_text::Language;
use serde_json::{Value, json};

use crate::functions::{to_number, to_text};
use crate::render::{A2uiSurface, Node};

pub fn render(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> Option<AnyElement> {
    let element = match node.component.as_str() {
        "Markdown" => {
            Markdown::new(node.eid("md"), node.text("source")).streaming(node.flag("streaming")).into_any_element()
        }
        "CodeBlock" => code_block(view, node),
        "ToolRun" => tool_run(node),
        "PlanChecklist" => plan_checklist(view, node),
        "PermissionPrompt" => permission_prompt(view, node, window, cx),
        "DiffReview" => diff_review(view, node, window, cx),
        "DecisionCard" => decision_card(view, node),
        "AgentStatus" => agent_status(node),
        "TokenUsage" => token_usage(node),
        "WorkflowGraph" => workflow_graph(view, node, window, cx),
        "InsightCarousel" => insight_carousel(node),
        "Blueprint" => blueprint(view, node, window, cx),
        "Question" => question(view, node, window, cx),
        "ReviewFinding" => review_finding(view, node, window, cx),
        _ => return None,
    };
    Some(element)
}

/* ------------------------------------------------ value helpers */

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// A non-empty text field (strings, numbers and booleans coerced).
fn field_text(value: &Value, key: &str) -> Option<SharedString> {
    value.get(key).map(to_text).filter(|text| !text.is_empty()).map(SharedString::from)
}

fn field_list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn strings(values: &[Value]) -> Vec<SharedString> {
    values.iter().filter_map(Value::as_str).map(|text| SharedString::from(text.to_owned())).collect()
}

fn numbers(values: &[Value]) -> Vec<f32> {
    values.iter().filter_map(to_number).map(|number| number as f32).collect()
}

/// A count or duration: finite and not negative.
fn whole(number: Option<f64>) -> Option<u64> {
    number.filter(|number| number.is_finite() && *number >= 0.).map(|number| number as u64)
}

/* ------------------------------------------------ stateful widgets */

/// A widget plus what it was built from (`key`) and last synced to (`state`).
struct Keyed<T, S> {
    key: Value,
    state: S,
    entity: Entity<T>,
}

/// The widget `kind` of an instance, built by `create` on first use and again whenever `key` changes. The flag is
/// true when `state` differs from the last call's, so the caller pushes it into the widget.
fn keyed<T: 'static, S: PartialEq + 'static>(
    view: &mut A2uiSurface,
    node: &Node,
    kind: &'static str,
    key: Value,
    state: S,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
    create: impl FnOnce(&mut Window, &mut Context<T>) -> T,
) -> (Entity<T>, bool) {
    let holder = view.widget::<Option<Keyed<T, S>>>(node, kind, window, cx, |_, _| None);
    let current =
        holder.read(cx).as_ref().filter(|held| held.key == key).map(|held| (held.entity.clone(), held.state == state));
    match current {
        Some((entity, true)) => (entity, false),
        Some((entity, false)) => {
            holder.update(cx, |held, _| {
                if let Some(held) = held {
                    held.state = state;
                }
            });
            (entity, true)
        }
        None => {
            let entity = cx.new(|cx| create(window, cx));
            let held = Keyed { key, state, entity: entity.clone() };
            holder.update(cx, |slot, _| *slot = Some(held));
            (entity, false)
        }
    }
}

/* ------------------------------------------------ CodeBlock */

fn language(name: &str) -> Language {
    match name {
        "tsx" => Language::Tsx,
        "typescript" => Language::TypeScript,
        "javascript" => Language::JavaScript,
        "json" => Language::Json,
        "kotlin" => Language::Kotlin,
        "go" => Language::Go,
        "rust" => Language::Rust,
        "python" => Language::Python,
        "bash" => Language::Bash,
        "diff" => Language::Diff,
        _ => Language::Plain,
    }
}

fn code_block(view: &A2uiSurface, node: &Node) -> AnyElement {
    let mut block = CodeBlock::new(node.eid("code"), node.text("code"))
        .show_line_numbers(node.flag("showLineNumbers"))
        .wrap(node.flag("wrap"))
        .applied(node.flag("applied"));
    if let Some(name) = node.str("language") {
        block = block.language(language(name));
    }
    if let Some(filename) = node.opt_text("filename") {
        block = block.filename(filename);
    }
    if node.str("variant") == Some("diff") {
        block = block.variant(CodeVariant::Diff);
    }
    if let Some(height) = node.number("maxHeight").filter(|height| *height > 0.) {
        block = block.max_height(px(height as f32));
    }
    if let Some(label) = node.opt_text("label") {
        block = block.label(label);
    }
    if let Some(apply) = view.action(node, "onApply") {
        block = block.on_apply(move |_, window, cx| apply(window, cx));
    }
    if let Some(insert) = view.action(node, "onInsert") {
        block = block.on_insert(move |_, window, cx| insert(window, cx));
    }
    block.into_any_element()
}

/* ------------------------------------------------ ToolRun */

fn tool_call(call: &Value) -> Option<ToolRunData> {
    let tool = field(call, "tool")?;
    let status = match field(call, "status") {
        Some("running") => ToolRunStatus::Running,
        Some("success") => ToolRunStatus::Success,
        Some("error") => ToolRunStatus::Error,
        Some("denied") => ToolRunStatus::Denied,
        _ => ToolRunStatus::Pending,
    };
    let mut data = ToolRunData::new(field(call, "id").unwrap_or(tool).to_owned(), tool.to_owned(), status);
    if let Some(title) = field_text(call, "title") {
        data = data.title(title);
    }
    if let Some(args) = call.get("args").and_then(Value::as_object) {
        for (key, value) in args {
            // Web shows `String(v)` for strings and JSON for everything else.
            let value = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            data = data.arg(key.clone(), value);
        }
    }
    if let Some(result) = field_text(call, "result") {
        let kind = match field(call, "resultKind") {
            Some("json") => ResultKind::Json,
            Some("diff") => ResultKind::Diff,
            Some("code") => ResultKind::Code,
            _ => ResultKind::Text,
        };
        data = data.result(result, kind);
    }
    if let Some(ms) = whole(call.get("durationMs").and_then(to_number)) {
        data = data.duration_ms(ms);
    }
    if let Some(error) = field_text(call, "error") {
        data = data.error(error);
    }
    Some(data)
}

fn tool_run(node: &Node) -> AnyElement {
    match node.get("call").and_then(tool_call) {
        Some(call) => ToolRun::new(node.eid("run"), call).into_any_element(),
        None => div().into_any_element(),
    }
}

/* ------------------------------------------------ PlanChecklist */

fn plan_item(item: &Value) -> Option<PlanItem> {
    let id = field(item, "id")?;
    let status = match field(item, "status") {
        Some("done") => PlanStatus::Done,
        Some("active") => PlanStatus::Active,
        Some("skipped") => PlanStatus::Skipped,
        Some("failed") => PlanStatus::Failed,
        _ => PlanStatus::Pending,
    };
    let mut plan = PlanItem::new(id.to_owned(), field_text(item, "label").unwrap_or_default(), status);
    if let Some(detail) = field_text(item, "detail") {
        plan = plan.detail(detail);
    }
    let children: Vec<PlanItem> = field_list(item, "children").iter().filter_map(plan_item).collect();
    if !children.is_empty() {
        plan = plan.children(children);
    }
    Some(plan)
}

fn plan_checklist(view: &A2uiSurface, node: &Node) -> AnyElement {
    let items: Vec<PlanItem> =
        node.get("items").and_then(Value::as_array).into_iter().flatten().filter_map(plan_item).collect();
    let mut checklist = PlanChecklist::new(node.eid("plan"), items);
    if let Some(title) = node.opt_text("title") {
        checklist = checklist.title(title);
    }
    if node.str("variant") == Some("capsules") {
        checklist = checklist.variant(PlanVariant::Capsules);
    }
    if let Some(toggle) = view.action_with(node, "onToggle") {
        checklist = checklist.on_toggle(move |id, window, cx| toggle(json!({ "itemId": id.to_string() }), window, cx));
    }
    checklist.into_any_element()
}

/* ------------------------------------------------ PermissionPrompt */

fn permission_action(action: &Value) -> PermissionAction {
    let tool = field_text(action, "tool").unwrap_or_default();
    let mut permission = PermissionAction::new(tool, field_text(action, "summary").unwrap_or_default());
    if let Some(command) = field_text(action, "command") {
        permission = permission.command(command);
    }
    let files = strings(field_list(action, "files"));
    if !files.is_empty() {
        permission = permission.files(files);
    }
    permission.risk(match field(action, "risk") {
        Some("medium") => Risk::Medium,
        Some("high") => Risk::High,
        _ => Risk::Low,
    })
}

fn permission_decision(name: &str) -> Option<PermissionDecision> {
    match name {
        "allow-once" => Some(PermissionDecision::AllowOnce),
        "allow-always" => Some(PermissionDecision::AllowAlways),
        "deny" => Some(PermissionDecision::Deny),
        _ => None,
    }
}

fn permission_name(decision: PermissionDecision) -> &'static str {
    match decision {
        PermissionDecision::AllowOnce => "allow-once",
        PermissionDecision::AllowAlways => "allow-always",
        PermissionDecision::Deny => "deny",
    }
}

fn permission_prompt(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    let action = node.get("action").cloned().unwrap_or(Value::Null);
    let key = json!([action, node.get("title"), node.get("description"), node.get("assistantName")]);
    let note = Some(to_text(&view.value(node, "decidedNote"))).filter(|note| !note.is_empty()).map(SharedString::from);
    let decided = permission_decision(&to_text(&view.value(node, "decided"))).map(|decision| (decision, note));
    let write_decided = view.writer(node, "decided");
    let write_note = node.raw.contains_key("decidedNote").then(|| view.writer(node, "decidedNote"));
    let on_decision = view.action(node, "onDecision");
    let initial = decided.clone();
    let (prompt, changed) = keyed(view, node, "prompt", key, decided.clone(), window, cx, |_, cx| {
        let mut prompt = PermissionPrompt::new(format!("{}/prompt", node.key), permission_action(&action), cx)
            .on_decision(move |decision, note, window, cx| {
                write_decided(Value::String(permission_name(decision).to_owned()), window, cx);
                if let Some(write_note) = &write_note {
                    write_note(Value::String(note.map(ToString::to_string).unwrap_or_default()), window, cx);
                }
                if let Some(on_decision) = &on_decision {
                    on_decision(window, cx);
                }
            });
        if let Some(name) = node.opt_text("assistantName") {
            prompt = prompt.assistant_name(name);
        }
        if let Some(title) = node.opt_text("title") {
            prompt = prompt.title(title);
        }
        if let Some(description) = node.opt_text("description") {
            prompt = prompt.description(description);
        }
        if let Some((decision, note)) = initial {
            prompt = prompt.decided(decision, note);
        }
        prompt
    });
    if changed {
        prompt.update(cx, |prompt, cx| prompt.set_decided(decided, cx));
    }
    prompt.into_any_element()
}

/* ------------------------------------------------ DiffReview */

fn diff_files(files: &Value) -> Vec<DiffFile> {
    let Some(files) = files.as_array() else { return Vec::new() };
    files
        .iter()
        .filter_map(|file| {
            let path = field(file, "path")?;
            let hunks = field_list(file, "hunks").iter().filter_map(|hunk| {
                let lines = field_list(hunk, "lines").iter().filter_map(Value::as_str).map(|raw| {
                    match raw.as_bytes().first() {
                        Some(b'+') => DiffLine::added(raw[1..].to_owned()),
                        Some(b'-') => DiffLine::removed(raw[1..].to_owned()),
                        Some(b' ') => DiffLine::context(raw[1..].to_owned()),
                        _ => DiffLine::context(raw.to_owned()),
                    }
                });
                let diff =
                    DiffHunk::new(field(hunk, "id")?.to_owned(), field_text(hunk, "header").unwrap_or_default(), lines);
                Some(match field(hunk, "status") {
                    Some("accepted") => diff.status(HunkStatus::Accepted),
                    Some("rejected") => diff.status(HunkStatus::Rejected),
                    Some("pending") => diff.status(HunkStatus::Pending),
                    _ => diff,
                })
            });
            let diff = DiffFile::new(path.to_owned(), hunks).kind(file_kind_from_name(path));
            let (added, removed) =
                (whole(file.get("added").and_then(to_number)), whole(file.get("removed").and_then(to_number)));
            Some(match (added, removed) {
                (Some(added), Some(removed)) => diff.counts(added as usize, removed as usize),
                _ => diff,
            })
        })
        .collect()
}

/// `files` with `status` set on the hunks `pick` selects (file index, hunk).
fn with_status(files: &Value, status: &str, pick: impl Fn(usize, &Value) -> bool) -> Value {
    let mut files = files.clone();
    for (index, file) in files.as_array_mut().into_iter().flatten().enumerate() {
        for hunk in file.get_mut("hunks").and_then(Value::as_array_mut).into_iter().flatten() {
            if pick(index, hunk)
                && let Some(hunk) = hunk.as_object_mut()
            {
                hunk.insert("status".into(), Value::String(status.to_owned()));
            }
        }
    }
    files
}

fn hunk_name(decision: HunkDecision) -> &'static str {
    match decision {
        HunkDecision::Accepted => "accepted",
        HunkDecision::Rejected => "rejected",
    }
}

fn diff_review(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let files = view.value(node, "files");
    // The files the handlers patch: the resolved value, advanced by each write so several decisions in one event
    // (a bulk decision) build on each other.
    let current = view.widget(node, "files", window, cx, |_, _| files.clone());
    current.update(cx, |current, _| {
        if *current != files {
            *current = files.clone();
        }
    });
    let write = view.writer(node, "files");
    let on_hunk = view.action_with(node, "onHunkDecision");
    // The GPUI review always shows Accept all and Reject all; without the agent's action it decides each pending
    // hunk in place (one `onHunkDecision` per hunk).
    let bulk = |status: &'static str, action: Option<Rc<dyn Fn(&mut Window, &mut App)>>| {
        let (current, write) = (current.clone(), write.clone());
        action.map(|action| {
            move |window: &mut Window, cx: &mut App| {
                let next = with_status(current.read(cx), status, |_, hunk| {
                    matches!(field(hunk, "status"), None | Some("pending"))
                });
                current.update(cx, |current, _| *current = next.clone());
                write(next, window, cx);
                action(window, cx);
            }
        })
    };
    let accept_all = bulk("accepted", view.action(node, "onAcceptAll"));
    let reject_all = bulk("rejected", view.action(node, "onRejectAll"));
    let layout = node.str("view").map(str::to_owned);
    let (review, changed) = keyed(view, node, "review", json!(layout), files.clone(), window, cx, |_, cx| {
        let mut review = DiffReview::new(format!("{}/review", node.key), diff_files(&files), cx)
            .default_view(if layout.as_deref() == Some("split") { DiffView::Split } else { DiffView::Unified })
            .on_hunk_decision(move |file, hunk, decision, window, cx| {
                let next = with_status(current.read(cx), hunk_name(decision), |index, item| {
                    index == file && field(item, "id") == Some(hunk.as_ref())
                });
                current.update(cx, |current, _| *current = next.clone());
                write(next, window, cx);
                if let Some(on_hunk) = &on_hunk {
                    let item =
                        json!({ "fileIndex": file, "hunkId": hunk.to_string(), "decision": hunk_name(decision) });
                    on_hunk(item, window, cx);
                }
            });
        if let Some(accept_all) = accept_all {
            review = review.on_accept_all(accept_all);
        }
        if let Some(reject_all) = reject_all {
            review = review.on_reject_all(reject_all);
        }
        review
    });
    if changed {
        review.update(cx, |review, cx| review.set_files(diff_files(&files), cx));
    }
    review.into_any_element()
}

/* ------------------------------------------------ DecisionCard */

fn decision_option(option: &Value) -> Option<DecisionOption> {
    let mut choice = DecisionOption::new(
        field(option, "id")?.to_owned(),
        field_text(option, "title").unwrap_or_default(),
        field_text(option, "description").unwrap_or_default(),
    )
    .pros(strings(field_list(option, "pros")))
    .cons(strings(field_list(option, "cons")))
    .recommended(option.get("recommended").and_then(Value::as_bool).unwrap_or(false));
    if let Some(effort) = match field(option, "effort") {
        Some("low") => Some(Effort::Low),
        Some("medium") => Some(Effort::Medium),
        Some("high") => Some(Effort::High),
        _ => None,
    } {
        choice = choice.effort(effort);
    }
    Some(choice)
}

fn decision_card(view: &A2uiSurface, node: &Node) -> AnyElement {
    let options: Vec<DecisionOption> =
        node.get("options").and_then(Value::as_array).into_iter().flatten().filter_map(decision_option).collect();
    let write = view.writer(node, "value");
    let select = write.clone();
    let confirm = view.action(node, "onConfirm");
    let mut card = DecisionCard::new(node.eid("decision"), options)
        .value(to_text(&view.value(node, "value")))
        .on_value_change(move |id, window, cx| select(Value::String(id.to_string()), window, cx))
        .on_confirm(move |id, window, cx| {
            write(Value::String(id.to_string()), window, cx);
            if let Some(confirm) = &confirm {
                confirm(window, cx);
            }
        });
    if let Some(title) = node.opt_text("title") {
        card = card.title(title);
    }
    card.into_any_element()
}

/* ------------------------------------------------ AgentStatus, TokenUsage */

fn agent_status(node: &Node) -> AnyElement {
    let state = match node.str("state") {
        Some("thinking") => AgentState::Thinking,
        Some("acting") => AgentState::Acting,
        Some("waiting") => AgentState::Waiting,
        Some("error") => AgentState::Error,
        Some("done") => AgentState::Done,
        _ => AgentState::Idle,
    };
    let mut status = AgentStatus::new(node.eid("status"), state).compact(node.flag("compact"));
    if let Some(name) = node.opt_text("name") {
        status = status.name(name);
    }
    if let Some(detail) = node.opt_text("detail") {
        status = status.detail(detail);
    }
    if let Some(model) = node.opt_text("model") {
        status = status.model(model);
    }
    if let Some(ms) = whole(node.number("elapsedMs")) {
        status = status.elapsed_ms(ms);
    }
    status.into_any_element()
}

fn token_usage(node: &Node) -> AnyElement {
    let mut usage = TokenUsage::new(node.eid("usage"));
    if let Some(tokens) = whole(node.number("input")) {
        usage = usage.input(tokens);
    }
    if let Some(tokens) = whole(node.number("output")) {
        usage = usage.output(tokens);
    }
    if let Some(tokens) = whole(node.number("cached")) {
        usage = usage.cached(tokens);
    }
    if let Some(cost) = node.number("cost").filter(|cost| cost.is_finite()) {
        usage = usage.cost(cost);
    }
    if let Some(currency) = node.opt_text("currency") {
        usage = usage.currency(currency);
    }
    if let Some(budget) = node.number("budget").filter(|budget| budget.is_finite() && *budget >= 0.) {
        usage = usage.budget(budget);
    }
    if let Some(period) = node.opt_text("period") {
        usage = usage.period(period);
    }
    let history = numbers(node.get("history").and_then(Value::as_array).map_or(&[], Vec::as_slice));
    usage.history(history).into_any_element()
}

/* ------------------------------------------------ WorkflowGraph */

fn flow_nodes(nodes: &Value) -> Vec<FlowNode> {
    let nodes = nodes.as_array().map_or(&[][..], Vec::as_slice);
    nodes
        .iter()
        .filter_map(|item| {
            let kind = match field(item, "kind") {
                Some("trigger") => NodeKind::Trigger,
                Some("agent") => NodeKind::Agent,
                Some("condition") => NodeKind::Condition,
                Some("output") => NodeKind::Output,
                _ => NodeKind::Tool,
            };
            let status = match field(item, "status") {
                Some("running") => NodeStatus::Running,
                Some("done") => NodeStatus::Done,
                Some("error") => NodeStatus::Error,
                _ => NodeStatus::Idle,
            };
            let mut flow =
                FlowNode::new(field(item, "id")?.to_owned(), field_text(item, "label").unwrap_or_default(), kind)
                    .status(status);
            if let Some(detail) = field_text(item, "detail") {
                flow = flow.detail(detail);
            }
            Some(flow)
        })
        .collect()
}

fn flow_edges(edges: &Value) -> Vec<FlowEdge> {
    let edges = edges.as_array().map_or(&[][..], Vec::as_slice);
    edges
        .iter()
        .filter_map(|item| {
            let edge = FlowEdge::new(field(item, "from")?.to_owned(), field(item, "to")?.to_owned());
            Some(match field_text(item, "label") {
                Some(label) => edge.label(label),
                None => edge,
            })
        })
        .collect()
}

fn workflow_graph(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    let nodes = node.get("nodes").cloned().unwrap_or(Value::Null);
    let edges = node.get("edges").cloned().unwrap_or(Value::Null);
    let horizontal = node.str("direction") == Some("horizontal");
    let on_click = view.action_with(node, "onNodeClick");
    let state = json!([nodes, edges]);
    let (graph, changed) = keyed(view, node, "graph", json!(horizontal), state, window, cx, |_, cx| {
        let mut graph = WorkflowGraph::new(format!("{}/graph", node.key), flow_nodes(&nodes), flow_edges(&edges), cx);
        if horizontal {
            graph = graph.direction(FlowDirection::Horizontal, cx);
        }
        if let Some(click) = on_click {
            graph = graph.on_node_click(move |id, window, cx| click(json!({ "nodeId": id.to_string() }), window, cx));
        }
        graph
    });
    if changed {
        graph.update(cx, |graph, cx| graph.set_graph(flow_nodes(&nodes), flow_edges(&edges), cx));
    }
    graph.into_any_element()
}

/* ------------------------------------------------ InsightCarousel */

fn insight(item: &Value) -> Option<Insight> {
    let mut insight = Insight::new(field(item, "id")?.to_owned(), field_text(item, "title").unwrap_or_default());
    if let Some(value) = field_text(item, "value") {
        insight = insight.value(value);
    }
    if let Some(delta) = item.get("delta").and_then(to_number) {
        insight = insight.delta(delta);
    }
    if let Some(body) = field_text(item, "body") {
        insight = insight.body(body);
    }
    let series = numbers(field_list(item, "series"));
    if !series.is_empty() {
        insight = insight.series(series);
    }
    let tone = match field(item, "tone") {
        Some("accent") => Some(Tone::Accent),
        Some("ai") => Some(Tone::Ai),
        Some("warning") => Some(Tone::Warning),
        Some("success") => Some(Tone::Success),
        Some("neutral") => Some(Tone::Neutral),
        Some("danger") => Some(Tone::Danger),
        Some("info") => Some(Tone::Info),
        _ => None,
    };
    if let Some(tone) = tone {
        insight = insight.tone(tone);
    }
    Some(insight)
}

fn insight_carousel(node: &Node) -> AnyElement {
    let insights: Vec<Insight> =
        node.get("insights").and_then(Value::as_array).into_iter().flatten().filter_map(insight).collect();
    // The page is the carousel's own keyed element state (uncontrolled), as on the web.
    let mut carousel = InsightCarousel::new(node.eid("insights"), insights);
    if let Some(size) = node.number("pageSize").filter(|size| *size >= 1.) {
        carousel = carousel.page_size(size as usize);
    }
    carousel.into_any_element()
}

/* ------------------------------------------------ Blueprint */

fn blueprint_nodes(nodes: &Value) -> Vec<BlueprintNode> {
    let nodes = nodes.as_array().map_or(&[][..], Vec::as_slice);
    nodes
        .iter()
        .filter_map(|item| {
            let kind = match field(item, "kind") {
                Some("agent") => BlueprintKind::Agent,
                Some("stream") => BlueprintKind::Stream,
                Some("function") => BlueprintKind::Function,
                Some("store") => BlueprintKind::Store,
                Some("library") => BlueprintKind::Library,
                Some("external") => BlueprintKind::External,
                _ => BlueprintKind::Service,
            };
            let mut node =
                BlueprintNode::new(field(item, "id")?.to_owned(), field_text(item, "label").unwrap_or_default(), kind);
            if let Some(detail) = field_text(item, "detail") {
                node = node.detail(detail);
            }
            if let Some(group) = field_text(item, "group") {
                node = node.group(group);
            }
            Some(node)
        })
        .collect()
}

fn blueprint_groups(groups: &Value) -> Vec<BlueprintGroup> {
    let groups = groups.as_array().map_or(&[][..], Vec::as_slice);
    groups
        .iter()
        .filter_map(|item| {
            let group = BlueprintGroup::new(field(item, "id")?.to_owned(), field_text(item, "label").unwrap_or_default());
            Some(match field_text(item, "parent") {
                Some(parent) => group.parent(parent),
                None => group,
            })
        })
        .collect()
}

fn blueprint_edges(edges: &Value) -> Vec<BlueprintEdge> {
    let edges = edges.as_array().map_or(&[][..], Vec::as_slice);
    edges
        .iter()
        .filter_map(|item| {
            let kind = match field(item, "kind") {
                Some("async") => BlueprintEdgeKind::Async,
                Some("dependency") => BlueprintEdgeKind::Dependency,
                _ => BlueprintEdgeKind::Data,
            };
            let edge = BlueprintEdge::new(field(item, "from")?.to_owned(), field(item, "to")?.to_owned()).kind(kind);
            Some(match field_text(item, "label") {
                Some(label) => edge.label(label),
                None => edge,
            })
        })
        .collect()
}

fn blueprint_flows(flows: &Value) -> Vec<BlueprintFlow> {
    let flows = flows.as_array().map_or(&[][..], Vec::as_slice);
    flows
        .iter()
        .filter_map(|item| {
            let steps = field_list(item, "steps").iter().filter_map(|step| {
                Some(BlueprintStep::new(
                    field(step, "from")?.to_owned(),
                    field(step, "to")?.to_owned(),
                    field_text(step, "text").unwrap_or_default(),
                ))
            });
            Some(BlueprintFlow::new(field(item, "id")?.to_owned(), field_text(item, "label").unwrap_or_default(), steps))
        })
        .collect()
}

fn blueprint(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let value = |key: &str| node.get(key).cloned().unwrap_or(Value::Null);
    let (nodes, groups, edges, flows) = (value("nodes"), value("groups"), value("edges"), value("flows"));
    let flow = to_text(&view.value(node, "flow"));
    let step = whole(view.value(node, "step").as_f64()).unwrap_or(0) as usize;
    let level = to_text(&view.value(node, "level"));
    let height = node.number("height").filter(|h| h.is_finite() && *h > 0.).map(|h| h as f32);
    let title = node.text("title");
    let state = json!([title.as_ref(), nodes, groups, edges, flows, height, flow, step, level]);
    let (write_flow, write_step, write_level) =
        (view.writer(node, "flow"), view.writer(node, "step"), view.writer(node, "level"));
    let on_click = view.action_with(node, "onNodeClick");
    let (initial_flow, initial_level) = (flow.clone(), level.clone());
    let (diagram, changed) = keyed(view, node, "blueprint", Value::Null, state, window, cx, |_, cx| {
        let mut diagram = Blueprint::new(format!("{}/blueprint", node.key), cx)
            .title(title.clone())
            .nodes(blueprint_nodes(&nodes))
            .groups(blueprint_groups(&groups))
            .edges(blueprint_edges(&edges))
            .flows(blueprint_flows(&flows))
            .default_step(step)
            .default_level(initial_level)
            .on_flow_change(move |id, window, cx| write_flow(Value::String(id.to_string()), window, cx))
            .on_step_change(move |step, window, cx| write_step(json!(step), window, cx))
            .on_level_change(move |id, window, cx| write_level(Value::String(id.to_string()), window, cx));
        if !initial_flow.is_empty() {
            diagram = diagram.default_flow(initial_flow);
        }
        if let Some(height) = height {
            diagram = diagram.height(height);
        }
        if let Some(click) = on_click {
            diagram = diagram.on_node_click(move |id, window, cx| click(json!({ "nodeId": id.to_string() }), window, cx));
        }
        diagram
    });
    if changed {
        diagram.update(cx, |diagram, cx| {
            let diagram_flows = blueprint_flows(&flows);
            diagram.set_diagram(
                title,
                blueprint_nodes(&nodes),
                blueprint_groups(&groups),
                blueprint_edges(&edges),
                diagram_flows,
                cx,
            );
            diagram.set_height(height, cx);
            diagram.set_flow((!flow.is_empty()).then(|| SharedString::from(flow)), cx);
            diagram.set_step(step, cx);
            diagram.set_level(level.into(), cx);
        });
    }
    diagram.into_any_element()
}

/* ------------------------------------------------ Question, ReviewFinding */

fn effort(value: &Value) -> Option<Effort> {
    match field(value, "effort") {
        Some("low") => Some(Effort::Low),
        Some("medium") => Some(Effort::Medium),
        Some("high") => Some(Effort::High),
        _ => None,
    }
}

fn thread(replies: &Value) -> Vec<ThreadReply> {
    let replies = replies.as_array().map_or(&[][..], Vec::as_slice);
    replies
        .iter()
        .filter_map(|item| {
            let mut reply = ThreadReply::new(field_text(item, "author")?, field_text(item, "text").unwrap_or_default())
                .agent(item.get("agent").and_then(Value::as_bool).unwrap_or(false));
            if let Some(id) = field_text(item, "id") {
                reply = reply.id(id);
            }
            if let Some(meta) = field_text(item, "meta") {
                reply = reply.meta(meta);
            }
            Some(reply)
        })
        .collect()
}

fn question_options(options: &Value) -> Vec<QuestionOption> {
    let options = options.as_array().map_or(&[][..], Vec::as_slice);
    options
        .iter()
        .filter_map(|item| {
            let mut option = QuestionOption::new(field(item, "id")?.to_owned(), field_text(item, "label").unwrap_or_default())
                .pros(strings(field_list(item, "pros")))
                .cons(strings(field_list(item, "cons")))
                .recommended(item.get("recommended").and_then(Value::as_bool).unwrap_or(false));
            if let Some(description) = field_text(item, "description") {
                option = option.description(description);
            }
            if let Some(effort) = effort(item) {
                option = option.effort(effort);
            }
            if let Some(detail) = field_text(item, "detail") {
                option = option.detail(detail);
            }
            Some(option)
        })
        .collect()
}

fn question_status(value: &Value) -> QuestionStatus {
    match value.as_str() {
        Some("sending") => QuestionStatus::Sending,
        Some("answered") => QuestionStatus::Answered,
        _ => QuestionStatus::Open,
    }
}

fn question(view: &mut A2uiSurface, node: &Node, window: &mut Window, cx: &mut Context<A2uiSurface>) -> AnyElement {
    let options = node.get("options").cloned().unwrap_or(Value::Null);
    let value: Vec<SharedString> = strings(view.value(node, "value").as_array().map_or(&[][..], Vec::as_slice));
    let other = SharedString::from(to_text(&view.value(node, "otherText")));
    let more = SharedString::from(to_text(&view.value(node, "moreText")));
    let labels = (node.opt_text("morePlaceholder"), node.opt_text("submitLabel"));
    let status = question_status(&view.value(node, "status"));
    let replies = view.value(node, "thread");
    let (title, description) = (node.text("title"), node.opt_text("description"));
    let flags = (node.flag("multiple"), node.flag("allowOther"), node.flag("allowMore"));
    let disabled = node.flag("disabled");
    let state = json!([
        title.as_ref(),
        description.as_ref().map(SharedString::as_ref),
        options,
        flags,
        value.iter().map(SharedString::as_ref).collect::<Vec<_>>(),
        other.as_ref(),
        more.as_ref(),
        labels.0.as_ref().map(SharedString::as_ref),
        labels.1.as_ref().map(SharedString::as_ref),
        view.value(node, "status"),
        replies,
        disabled
    ]);
    // The thread the reply handler appends to: the resolved value, advanced by each write.
    let current = view.widget(node, "thread", window, cx, |_, _| replies.clone());
    current.update(cx, |current, _| {
        if *current != replies {
            *current = replies.clone();
        }
    });
    let (write_value, write_other, write_more, write_status, write_thread) = (
        view.writer(node, "value"),
        view.writer(node, "otherText"),
        view.writer(node, "moreText"),
        view.writer(node, "status"),
        view.writer(node, "thread"),
    );
    let on_submit = view.action(node, "onSubmit");
    let on_reply = view.action_with(node, "onReply");
    let initial = (value.clone(), other.clone(), more.clone(), labels.clone(), title.clone(), description.clone());
    let (widget, changed) = keyed(view, node, "question", Value::Null, state, window, cx, |_, cx| {
        let (value, other, more, (more_placeholder, submit_label), title, description) = initial;
        let mut question = Question::new(format!("{}/question", node.key), cx)
            .title(title)
            .options(question_options(&options))
            .multiple(flags.0)
            .allow_other(flags.1)
            .allow_more(flags.2)
            .default_value(value)
            .default_other_text(other)
            .default_more_text(more)
            .status(status)
            .thread(thread(&replies))
            .disabled(disabled)
            .on_value_change(move |value, window, cx| {
                write_value(Value::Array(value.iter().map(|v| Value::String(v.to_string())).collect()), window, cx)
            })
            .on_other_text_change(move |text, window, cx| write_other(Value::String(text.to_string()), window, cx))
            .on_more_text_change(move |text, window, cx| write_more(Value::String(text.to_string()), window, cx))
            .on_submit(move |_, _, window, cx| {
                write_status(Value::String("answered".into()), window, cx);
                if let Some(submit) = &on_submit {
                    submit(window, cx);
                }
            });
        if let Some(placeholder) = more_placeholder {
            question = question.more_placeholder(placeholder);
        }
        if let Some(label) = submit_label {
            question = question.submit_label(label);
        }
        if let Some(description) = description {
            question = question.description(description);
        }
        if let Some(reply) = on_reply {
            question = question.on_reply(move |text, window, cx| {
                let mut next = current.read(cx).as_array().cloned().unwrap_or_default();
                next.push(json!({ "author": "You", "text": text.to_string() }));
                let next = Value::Array(next);
                current.update(cx, |current, _| *current = next.clone());
                write_thread(next, window, cx);
                reply(json!({ "text": text.to_string() }), window, cx);
            });
        }
        question
    });
    if changed {
        widget.update(cx, |question, cx| {
            question.set_title(title, description, cx);
            question.set_options(question_options(&options), cx);
            question.set_flags(flags.0, flags.1, flags.2, cx);
            question.set_value(value, cx);
            question.set_other_text(other, window, cx);
            question.set_more_text(more, window, cx);
            question.set_labels(labels.0, labels.1, cx);
            question.set_status(Some(status), cx);
            question.set_thread(thread(&replies), cx);
            question.set_disabled(disabled, cx);
        });
    }
    widget.into_any_element()
}

fn findings(findings: &Value) -> Vec<Finding> {
    let findings = findings.as_array().map_or(&[][..], Vec::as_slice);
    let line = |item: &Value, key: &str| whole(item.get(key).and_then(to_number)).map(|n| n as u32);
    findings
        .iter()
        .filter_map(|item| {
            let severity = match field(item, "severity") {
                Some("blocker") => FindingSeverity::Blocker,
                Some("minor") => FindingSeverity::Minor,
                Some("nit") => FindingSeverity::Nit,
                _ => FindingSeverity::Major,
            };
            let status = match field(item, "status") {
                Some("applying") => FindingStatus::Applying,
                Some("resolved") => FindingStatus::Resolved,
                Some("dismissed") => FindingStatus::Dismissed,
                _ => FindingStatus::Open,
            };
            let mut finding = Finding::new(
                field(item, "id")?.to_owned(),
                severity,
                field_text(item, "title").unwrap_or_default(),
                field_text(item, "file").unwrap_or_default(),
                line(item, "line").unwrap_or(1),
            )
            .status(status)
            .fix(strings(field_list(item, "fix")))
            .replies(thread(item.get("replies").unwrap_or(&Value::Null)));
            finding.end_line = line(item, "endLine");
            finding.reviewer = field_text(item, "reviewer");
            finding.category = field_text(item, "category");
            finding.code = field_text(item, "code");
            finding.code_start = line(item, "codeStart");
            finding.reasoning = field_text(item, "reasoning");
            finding.fix_start = line(item, "fixStart");
            finding.resolution = field_text(item, "resolution");
            Some(finding)
        })
        .collect()
}

/// `findings` with `change` applied to the finding `id`.
fn with_finding(findings: &Value, id: &str, change: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Value {
    let mut findings = findings.clone();
    if let Some(item) =
        findings.as_array_mut().into_iter().flatten().find(|item| field(item, "id") == Some(id)).and_then(Value::as_object_mut)
    {
        change(item);
    }
    findings
}

fn review_finding(
    view: &mut A2uiSurface,
    node: &Node,
    window: &mut Window,
    cx: &mut Context<A2uiSurface>,
) -> AnyElement {
    let items = view.value(node, "findings");
    let active = to_text(&view.value(node, "active"));
    let hint = node.opt_text("applyHint");
    let disabled = node.flag("disabled");
    let state = json!([items, active, hint.as_ref().map(SharedString::as_ref), disabled]);
    // The findings the handlers patch: the resolved value, advanced by each write.
    let current = view.widget(node, "findings", window, cx, |_, _| items.clone());
    current.update(cx, |current, _| {
        if *current != items {
            *current = items.clone();
        }
    });
    let write = view.writer(node, "findings");
    let write_active = view.writer(node, "active");
    // One handler per status action: write the finding's new status, then fire the action with its id.
    let status_action = |status: &'static str, action: Option<Rc<dyn Fn(Value, &mut Window, &mut App)>>| {
        let (current, write) = (current.clone(), write.clone());
        move |id: &SharedString, window: &mut Window, cx: &mut App| {
            let next = with_finding(current.read(cx), id, |item| {
                item.insert("status".into(), Value::String(status.into()));
            });
            current.update(cx, |current, _| *current = next.clone());
            write(next, window, cx);
            if let Some(action) = &action {
                action(json!({ "findingId": id.to_string() }), window, cx);
            }
        }
    };
    let apply = status_action("applying", view.action_with(node, "onApplyFix"));
    let dismiss = status_action("dismissed", view.action_with(node, "onDismiss"));
    let reopen = status_action("open", view.action_with(node, "onReopen"));
    let on_reply = view.action_with(node, "onReply");
    let reply = {
        let (current, write) = (current.clone(), write.clone());
        move |id: &SharedString, text: &SharedString, window: &mut Window, cx: &mut App| {
            let next = with_finding(current.read(cx), id, |item| {
                let replies = item.entry("replies").or_insert_with(|| Value::Array(Vec::new()));
                if let Some(replies) = replies.as_array_mut() {
                    replies.push(json!({ "author": "You", "text": text.to_string() }));
                }
            });
            current.update(cx, |current, _| *current = next.clone());
            write(next, window, cx);
            if let Some(on_reply) = &on_reply {
                on_reply(json!({ "findingId": id.to_string(), "text": text.to_string() }), window, cx);
            }
        }
    };
    let initial = (active.clone(), hint.clone());
    let (widget, changed) = keyed(view, node, "findings", Value::Null, state, window, cx, |_, cx| {
        let (active, hint) = initial;
        let mut review = ReviewFinding::new(format!("{}/findings", node.key), findings(&items), cx)
            .disabled(disabled)
            .on_active_change(move |id, window, cx| write_active(Value::String(id.to_string()), window, cx))
            .on_apply_fix(apply)
            .on_dismiss(dismiss)
            .on_reopen(reopen)
            .on_reply(reply);
        if !active.is_empty() {
            review = review.default_active(active);
        }
        if let Some(hint) = hint {
            review = review.apply_hint(hint);
        }
        review
    });
    if changed {
        widget.update(cx, |review, cx| {
            review.set_findings(findings(&items), cx);
            review.set_active((!active.is_empty()).then(|| SharedString::from(active)), cx);
            review.set_apply_hint(hint, cx);
            review.set_disabled(disabled, cx);
        });
    }
    widget.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::processor::{MessageProcessor, ValidationConfig};
    use crate::eval::Scope;
    use crate::render::A2uiSession;
    use horizon_agents::{MORE, SUBMIT_LABEL};
    use gpui::{Focusable, ParentElement, Render, Styled, TestAppContext, VisualTestContext};

    struct Host {
        surface: Entity<A2uiSurface>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(800.)).h(px(900.)).child(self.surface.clone())
        }
    }

    /// A surface holding one Question with `extra` props; `moreText` and `value` bound to `/answer/*`.
    fn surface(
        cx: &mut TestAppContext,
        extra: Value,
        relaxed: bool,
    ) -> (Entity<A2uiSession>, Entity<A2uiSurface>, &mut VisualTestContext) {
        let mut question = json!({
            "id": "root", "component": "Question", "title": "Where should notes live?", "allowMore": true,
            "options": [{ "id": "sqlite", "label": "SQLite" }, { "id": "json", "label": "JSON files" }],
            "value": { "@path": "/answer/value" }, "moreText": { "@path": "/answer/more" }
        });
        question.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let messages = json!([
            { "version": "1.0", "createSurface": { "surfaceId": "s", "catalogId": crate::catalog::HORIZON_CATALOG_ID } },
            { "version": "1.0", "updateComponents": { "surfaceId": "s", "components": [question] } },
            { "version": "1.0", "updateDataModel": { "surfaceId": "s", "path": "/", "value": { "answer": { "value": [], "more": "" } } } }
        ]);
        cx.update(|cx| {
            cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light).reduced_motion(true)));
            gpui_base::init(cx);
        });
        // `submitLabel` is not in the vendored catalog until it matches @horizonloop/a2ui 0.4.14.
        let validation = ValidationConfig { allow_unknown_elements: relaxed, ..ValidationConfig::STRICT };
        let processor = MessageProcessor::new([Catalog::basic(), Catalog::horizon()]).with_validation(validation);
        let (host, cx) = cx.add_window_view(move |_, cx| {
            let session = cx.new(|_| A2uiSession::new(processor));
            session.update(cx, |session, cx| session.process(&messages, cx)).unwrap();
            Host { surface: cx.new(|cx| A2uiSurface::new(session, "s", cx)) }
        });
        cx.run_until_parked();
        let surface = cx.read(|cx| host.read(cx).surface.clone());
        let session = cx.read(|cx| surface.read(cx).session().clone());
        (session, surface, cx)
    }

    fn question(surface: &Entity<A2uiSurface>, cx: &mut VisualTestContext) -> Entity<Question> {
        cx.read(|cx| {
            surface
                .read(cx)
                .widgets
                .values()
                .find_map(|held| held.clone().downcast::<Option<Keyed<Question, Value>>>().ok())
                .and_then(|holder| holder.read(cx).as_ref().map(|held| held.entity.clone()))
                .expect("a Question widget")
        })
    }

    fn data(session: &Entity<A2uiSession>, path: &str, cx: &mut VisualTestContext) -> Value {
        cx.read(|cx| {
            let surface = session.read(cx).processor().surface("s").unwrap();
            surface.data.get(path).unwrap().cloned().unwrap_or(Value::Null)
        })
    }

    #[gpui::test]
    fn tell_me_more_opens_its_field_and_writes_more_text(cx: &mut TestAppContext) {
        let extra = json!({ "submitLabel": "Save choice", "morePlaceholder": "Ask about storage" });
        let (session, surface, cx) = surface(cx, extra, true);
        let q = question(&surface, cx);
        assert_eq!(q.read_with(cx, |q, _| q.send_label()), "Save choice");
        assert!(q.read_with(cx, |q, _| q.more_field_open().is_none()));

        q.update_in(cx, |q, window, cx| q.pick(MORE, window, cx));
        cx.run_until_parked();
        assert_eq!(data(&session, "/answer/value", cx), json!([MORE]));
        assert_eq!(q.read_with(cx, |q, _| q.send_label()), "Ask");
        let field = q.read_with(cx, |q, _| q.more_field_open().cloned()).expect("the Tell me more field opens");

        let input = field.read_with(cx, |field, _| field.input().clone());
        cx.update(|window, cx| input.read(cx).focus_handle(cx).focus(window, cx));
        cx.simulate_input("How slow is JSON?");
        cx.run_until_parked();
        assert_eq!(data(&session, "/answer/more", cx), json!("How slow is JSON?"));
        assert_eq!(q.read_with(cx, |q, _| q.more_text().clone()), "How slow is JSON?");

        // The agent's write reaches the field.
        session.update(cx, |session, cx| session.write("s", "/answer/more", &Scope::default(), json!("Why SQLite?"), cx));
        cx.run_until_parked();
        assert_eq!(field.read_with(cx, |field, _| field.value()), "Why SQLite?");

        // Another pick closes the field and restores the label.
        q.update_in(cx, |q, window, cx| q.pick("json", window, cx));
        cx.run_until_parked();
        assert!(q.read_with(cx, |q, _| q.more_field_open().is_none()));
        assert_eq!(q.read_with(cx, |q, _| q.send_label()), "Save choice");
    }

    #[gpui::test]
    fn a_question_without_the_new_props_is_unchanged(cx: &mut TestAppContext) {
        let (_, surface, cx) = surface(cx, json!({}), false);
        let q = question(&surface, cx);
        assert_eq!(q.read_with(cx, |q, _| q.send_label()), SUBMIT_LABEL);
        assert!(q.read_with(cx, |q, _| q.more_field_open().is_none()));
        q.update_in(cx, |q, window, cx| q.pick("sqlite", window, cx));
        cx.run_until_parked();
        assert_eq!(q.read_with(cx, |q, _| (q.send_label(), q.status_line())), ("Send answer".into(), "1 picked · not sent yet".into()));
        assert!(q.read_with(cx, |q, _| q.more_field_open().is_none()));
    }
}
