//! `Query` and `Mutation` tool calls (lang-core `runtime/queryManager.ts`), without an async runtime: a fetch is a
//! [`ToolCall`] the host runs, and its answer comes back through [`QueryManager::complete`].

use std::collections::HashMap;

use serde_json::{Map, Value as Json};

use super::error::{ErrorCode, ErrorSource, OpenUiError};
use super::evaluator::{EvalContext, evaluate};
use super::library::RuntimeFunction;
use super::parser::QueryStatement;
use super::value::{Obj, Value, js_number_string};

/// Why a tool call failed.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolFailure {
    /// No tool of that name; `available` names the ones there are.
    NotFound { available: Vec<String> },
    /// An MCP tool answered with an error.
    Mcp(String),
    /// The call failed.
    Failed(String),
}

/// A tool call for the host to run.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: u64,
    pub tool: String,
    pub args: Value,
}

/// What a finished call was for.
#[derive(Clone, Debug)]
pub enum Finished {
    Query,
    /// A mutation: whether it succeeded (a running plan continues or stops), or `None` when stale.
    Mutation { statement_id: String, ok: Option<bool> },
}

#[derive(Clone, Debug)]
enum Pending {
    Query { key: String, statement_id: String, tool: String },
    Mutation { statement_id: String, generation: u64, tool: String },
}

#[derive(Clone, Debug)]
struct QueryEntry {
    tool: String,
    args: Value,
    defaults: Value,
    key: String,
    prev_key: Option<String>,
    loading: bool,
    refresh: f64,
    needs_refetch: bool,
    waiting: bool,
    wait_for: Vec<String>,
    error: Option<OpenUiError>,
}

#[derive(Clone, Debug)]
struct MutationEntry {
    tool: String,
    result: Value,
    error: Option<OpenUiError>,
}

#[derive(Clone, Debug, Default)]
struct CacheEntry {
    /// `None` before the first answer (`null` is an answer).
    data: Option<Value>,
    in_flight: bool,
    failed: bool,
}

/// What evaluation of query args reads: the state, the library's functions and actions.
pub struct Env<'a> {
    pub get_state: &'a dyn Fn(&str) -> Value,
    pub functions: Option<&'a HashMap<String, RuntimeFunction>>,
    pub actions: Option<&'a Map<String, Json>>,
}

/// One message's queries and mutations.
#[derive(Debug, Default)]
pub struct QueryManager {
    has_tools: bool,
    queries: Vec<(String, QueryEntry)>,
    mutations: Vec<(String, MutationEntry)>,
    cache: HashMap<String, CacheEntry>,
    statements: Vec<QueryStatement>,
    nodes: HashMap<String, Node>,
    /// Per reader: the results it read when its node was built.
    seen: HashMap<String, Vec<(String, Option<Value>)>>,
    outbox: Vec<ToolCall>,
    pending: HashMap<u64, Pending>,
    next_id: u64,
    disposed: bool,
    generation: u64,
    /// Something a reader sees changed since the last [`QueryManager::take_changed`].
    changed: bool,
}

#[derive(Clone, Debug)]
struct Node {
    statement_id: String,
    tool: String,
    args: Value,
    defaults: Value,
    deps: Option<Value>,
    refresh: f64,
    wait_for: Vec<String>,
}

/// `JSON.stringify` with sorted keys at every level; `undefined`, NaN and the infinities kept apart.
fn stable(value: &Value) -> String {
    match value {
        Value::Undefined => "\"__undefined__\"".into(),
        Value::Null => "null".into(),
        Value::Num(n) if n.is_nan() => "\"__NaN__\"".into(),
        Value::Num(n) if n.is_infinite() => if *n > 0.0 { "\"__Inf__\"" } else { "\"__-Inf__\"" }.into(),
        Value::Num(n) => js_number_string(*n),
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => super::value::json_string(s),
        Value::Arr(items) => format!("[{}]", items.iter().map(stable).collect::<Vec<_>>().join(",")),
        Value::Obj(obj) => {
            let mut keys: Vec<&String> = obj.keys().collect();
            keys.sort();
            let parts: Vec<String> =
                keys.into_iter().map(|k| format!("{}:{}", super::value::json_string(k), stable(obj.get(k).unwrap()))).collect();
            format!("{{{}}}", parts.join(","))
        }
        other => stable(&Value::from_json(&other.to_json())),
    }
}

fn cache_key(tool: &str, args: &Value, deps: &Option<Value>) -> String {
    let deps = deps.as_ref().map(|d| format!("::{}", stable(d))).unwrap_or_default();
    format!("{tool}::{}{deps}", stable(args))
}

impl QueryManager {
    pub fn new(has_tools: bool) -> Self {
        QueryManager { has_tools, ..QueryManager::default() }
    }

    /// Drops every cached result and pending call (a new tool provider).
    pub fn reset(&mut self, has_tools: bool) {
        *self = QueryManager::new(has_tools);
    }

    fn query(&self, id: &str) -> Option<&QueryEntry> {
        self.queries.iter().find(|(k, _)| k == id).map(|(_, q)| q)
    }

    fn query_mut(&mut self, id: &str) -> Option<&mut QueryEntry> {
        self.queries.iter_mut().find(|(k, _)| k == id).map(|(_, q)| q)
    }

    fn mutation_mut(&mut self, id: &str) -> Option<&mut MutationEntry> {
        self.mutations.iter_mut().find(|(k, _)| k == id).map(|(_, m)| m)
    }

    /// The answer, or the previous one while refetching; `None` before the first.
    fn data(&self, id: &str) -> Option<Value> {
        let q = self.query(id)?;
        let data = self.cache.get(&q.key).and_then(|e| e.data.clone());
        if data.is_some() || q.prev_key.is_none() {
            return data;
        }
        q.prev_key.as_ref().and_then(|k| self.cache.get(k)).and_then(|e| e.data.clone())
    }

    /// A query's value: its answer, else its defaults; null for an unknown query.
    pub fn result(&self, id: &str) -> Value {
        let Some(q) = self.query(id) else { return Value::Null };
        self.data(id).unwrap_or_else(|| q.defaults.clone())
    }

    /// A mutation's `{status, data, error}`, or `None` for an unknown one.
    pub fn mutation_result(&self, id: &str) -> Option<Value> {
        self.mutations.iter().find(|(k, _)| k == id).map(|(_, m)| m.result.clone())
    }

    /// What a reference reads: a mutation's result, else a query's.
    pub fn resolve(&self, id: &str) -> Value {
        self.mutation_result(id).unwrap_or_else(|| self.result(id))
    }

    fn snapshot(&self) -> HashMap<String, Value> {
        let mut out: HashMap<String, Value> = self.queries.iter().map(|(k, _)| (k.clone(), self.result(k))).collect();
        for (k, m) in &self.mutations {
            out.insert(k.clone(), m.result.clone());
        }
        out
    }

    fn pending_query(&self, id: &str, seen: &mut Vec<String>) -> bool {
        let Some(q) = self.query(id) else { return false };
        if seen.iter().any(|s| s == id) {
            return false;
        }
        seen.push(id.to_owned());
        q.loading || (q.waiting && q.wait_for.iter().any(|d| self.pending_query(d, seen)))
    }

    /// A query is loading or waiting on one that is.
    pub fn is_loading(&self) -> bool {
        self.queries.iter().any(|(k, _)| self.pending_query(k, &mut Vec::new()))
    }

    /// Query errors, then mutation errors.
    pub fn errors(&self) -> Vec<OpenUiError> {
        self.queries
            .iter()
            .filter_map(|(_, q)| q.error.clone())
            .chain(self.mutations.iter().filter_map(|(_, m)| m.error.clone()))
            .collect()
    }

    /// The failed queries.
    pub fn failed(&self) -> Vec<String> {
        self.queries.iter().filter(|(_, q)| q.error.is_some()).map(|(k, _)| k.clone()).collect()
    }

    /// The tool calls to run.
    pub fn take_calls(&mut self) -> Vec<ToolCall> {
        std::mem::take(&mut self.outbox)
    }

    /// Whether a result a reader sees changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The queries that poll, with their interval in seconds.
    pub fn polling(&self) -> Vec<(String, f64)> {
        self.queries.iter().filter(|(_, q)| q.refresh > 0.0).map(|(k, q)| (k.clone(), q.refresh)).collect()
    }

    fn node(&self, stmt: &QueryStatement, env: &Env) -> Node {
        let snapshot = self.snapshot();
        let resolve = |name: &str| snapshot.get(name).cloned().unwrap_or(Value::Null);
        let cx = EvalContext {
            get_state: env.get_state,
            resolve_ref: &resolve,
            extra_scope: None,
            functions: env.functions,
            actions: env.actions,
            report_error: None,
        };
        let tool = match stmt.tool.as_ref().map(|t| evaluate(t, &cx, None)) {
            None => String::new(),
            Some(Value::Str(s)) => s.to_string(),
            Some(other) => other.js_string(),
        };
        let deps: Obj = stmt.deps.iter().map(|d| (d.clone(), (env.get_state)(d))).collect();
        Node {
            statement_id: stmt.statement_id.clone(),
            tool,
            args: stmt.args.as_ref().map_or(Value::Null, |a| evaluate(a, &cx, None)),
            defaults: stmt.defaults.as_ref().map_or(Value::Null, |a| evaluate(a, &cx, None)),
            deps: (!deps.is_empty()).then(|| Value::from(deps)),
            refresh: stmt.refresh.as_ref().map_or(0.0, |a| evaluate(a, &cx, None).to_number()),
            wait_for: stmt.wait_for.clone(),
        }
    }

    fn build(&mut self, stmt: &QueryStatement, env: &Env) -> Node {
        let reads = stmt.wait_for.iter().map(|id| (id.clone(), self.data(id))).collect();
        let node = self.node(stmt, env);
        self.seen.insert(stmt.statement_id.clone(), reads);
        self.nodes.insert(stmt.statement_id.clone(), node.clone());
        node
    }

    /// Runs the program's queries: each with its current args, a reader of another query once that one has a
    /// result (lang-core `evaluateStatements`).
    pub fn evaluate_statements(&mut self, statements: &[QueryStatement], env: &Env) {
        if self.disposed {
            return;
        }
        self.statements = statements.to_vec();
        self.nodes.clear();
        self.seen.clear();
        let nodes: Vec<Node> = statements.iter().map(|s| self.build(s, env)).collect();
        self.apply(nodes);
        self.reevaluate_readers(env);
    }

    fn reevaluate_readers(&mut self, env: &Env) {
        for _ in 0..=self.statements.len() {
            if self.disposed {
                return;
            }
            let stale: Vec<bool> = self
                .statements
                .iter()
                .map(|s| {
                    let seen = self.seen.get(&s.statement_id);
                    s.wait_for.iter().any(|id| {
                        let before = seen.and_then(|reads| reads.iter().find(|(k, _)| k == id)).and_then(|(_, v)| v.clone());
                        match (self.data(id), before) {
                            (None, None) => false,
                            (Some(a), Some(b)) => !a.same(&b),
                            _ => true,
                        }
                    })
                })
                .collect();
            if !stale.contains(&true) {
                return;
            }
            let statements = self.statements.clone();
            let nodes = statements
                .iter()
                .zip(stale)
                .map(|(s, stale)| if stale { self.build(s, env) } else { self.nodes[&s.statement_id].clone() })
                .collect();
            self.apply(nodes);
        }
    }

    fn apply(&mut self, nodes: Vec<Node>) {
        if self.disposed {
            return;
        }
        let active: Vec<&str> = nodes.iter().map(|n| n.statement_id.as_str()).collect();
        let removed: Vec<QueryEntry> = self
            .queries
            .iter()
            .filter(|(k, _)| !active.contains(&k.as_str()))
            .map(|(_, q)| q.clone())
            .collect();
        if !removed.is_empty() {
            self.queries.retain(|(k, _)| active.contains(&k.as_str()));
            self.changed = true;
            for q in removed {
                self.cleanup(&q.key);
                if let Some(prev) = &q.prev_key {
                    self.cleanup(prev);
                }
            }
        }
        for node in nodes {
            let key = cache_key(&node.tool, &node.args, &node.deps);
            match self.query_mut(&node.statement_id) {
                Some(existing) => {
                    if existing.key != key {
                        existing.prev_key = Some(existing.key.clone());
                    }
                    existing.tool = node.tool.clone();
                    existing.args = node.args.clone();
                    if existing.defaults != node.defaults {
                        existing.defaults = node.defaults.clone();
                    }
                    existing.key = key.clone();
                }
                None => {
                    self.queries.push((
                        node.statement_id.clone(),
                        QueryEntry {
                            tool: node.tool.clone(),
                            args: node.args.clone(),
                            defaults: node.defaults.clone(),
                            key: key.clone(),
                            prev_key: None,
                            loading: false,
                            refresh: 0.0,
                            needs_refetch: false,
                            waiting: false,
                            wait_for: Vec::new(),
                            error: None,
                        },
                    ));
                    self.changed = true;
                }
            }
            let waiting = node.wait_for.iter().any(|d| self.data(d).is_none());
            let q = self.query_mut(&node.statement_id).expect("query");
            q.wait_for = node.wait_for.clone();
            q.waiting = waiting;
            q.refresh = if node.refresh.is_finite() && node.refresh > 0.0 { node.refresh } else { 0.0 };
            if waiting {
                continue;
            }
            let entry = self.cache.get(&key);
            let settled = entry.is_some_and(|e| e.data.is_some() || e.failed);
            if self.has_tools && !settled && !entry.is_some_and(|e| e.in_flight) {
                self.fetch(&key, &node.statement_id);
            }
        }
    }

    fn cleanup(&mut self, key: &str) {
        if self.queries.iter().any(|(_, q)| q.key == key || q.prev_key.as_deref() == Some(key)) {
            return;
        }
        self.cache.remove(key);
    }

    fn fetch(&mut self, key: &str, statement_id: &str) {
        if !self.has_tools {
            return;
        }
        let Some(q) = self.query(statement_id) else { return };
        let (tool, args) = (q.tool.clone(), q.args.clone());
        self.cache.entry(key.to_owned()).or_default().in_flight = true;
        if let Some(q) = self.query_mut(statement_id) {
            q.loading = true;
        }
        self.changed = true;
        let id = self.next_call_id();
        let args = if args.is_nullish() { Value::from(Obj::new()) } else { args };
        self.outbox.push(ToolCall { id, tool: tool.clone(), args });
        self.pending.insert(id, Pending::Query { key: key.to_owned(), statement_id: statement_id.to_owned(), tool });
    }

    fn next_call_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Refetches `ids`, or every query (a `@Run` of a query, a retry). A query in flight refetches after it lands.
    pub fn invalidate(&mut self, ids: &[String]) {
        if self.disposed || !self.has_tools {
            return;
        }
        let targets: Vec<String> = if ids.is_empty() {
            self.queries.iter().map(|(k, _)| k.clone()).collect()
        } else {
            ids.iter().filter(|id| self.query(id).is_some()).cloned().collect()
        };
        for id in targets {
            let Some(q) = self.query(&id) else { continue };
            if q.waiting {
                continue;
            }
            let key = q.key.clone();
            if self.cache.get(&key).is_some_and(|e| e.in_flight) {
                self.query_mut(&id).expect("query").needs_refetch = true;
            } else {
                self.fetch(&key, &id);
            }
        }
    }

    /// A polling tick of query `id`.
    pub fn poll(&mut self, id: &str) {
        if self.disposed || !self.has_tools {
            return;
        }
        let Some(q) = self.query(id) else { return };
        if q.waiting {
            return;
        }
        let key = q.key.clone();
        if !self.cache.get(&key).is_some_and(|e| e.in_flight) {
            self.fetch(&key, id);
        }
    }

    /// The program's mutations: `(statement, tool)`.
    pub fn register_mutations(&mut self, nodes: &[(String, String)]) {
        let before = self.mutations.len();
        self.mutations.retain(|(k, _)| nodes.iter().any(|(id, _)| id == k));
        if self.mutations.len() != before {
            self.changed = true;
        }
        for (id, tool) in nodes {
            match self.mutation_mut(id) {
                Some(m) => {
                    if m.tool != *tool {
                        m.tool = tool.clone();
                        m.result = idle(true);
                        m.error = None;
                        self.changed = true;
                    }
                }
                None => {
                    self.mutations.push((id.clone(), MutationEntry { tool: tool.clone(), result: idle(false), error: None }));
                    self.changed = true;
                }
            }
        }
    }

    /// Starts mutation `id` with `args`: the call to wait for, or `None` when it cannot run (no tools, unknown, or
    /// already running).
    pub fn fire_mutation(&mut self, id: &str, args: Value) -> Option<u64> {
        if self.disposed || !self.has_tools {
            return None;
        }
        let generation = self.generation;
        let m = self.mutation_mut(id)?;
        if m.result.get("status").as_str() == Some("loading") {
            return None;
        }
        m.result = status("loading");
        let tool = m.tool.clone();
        self.changed = true;
        let call = self.next_call_id();
        self.outbox.push(ToolCall { id: call, tool: tool.clone(), args });
        self.pending.insert(call, Pending::Mutation { statement_id: id.to_owned(), generation, tool });
        Some(call)
    }

    /// The answer to call `id`. Readers of a query that changed are evaluated again with `env`.
    pub fn complete(&mut self, id: u64, outcome: Result<Value, ToolFailure>, env: &Env) -> Option<Finished> {
        let pending = self.pending.remove(&id)?;
        match pending {
            Pending::Query { key, statement_id, tool } => {
                if self.disposed {
                    return Some(Finished::Query);
                }
                let current = self.query(&statement_id).is_some_and(|q| q.key == key);
                if current {
                    match outcome {
                        Ok(data) => {
                            let entry = self.cache.entry(key.clone()).or_default();
                            entry.data = Some(if data.is_nullish() { Value::Null } else { data });
                            entry.failed = false;
                            for (_, q) in &mut self.queries {
                                if q.key == key {
                                    q.error = None;
                                }
                            }
                            let q = self.query_mut(&statement_id).expect("query");
                            if let Some(prev) = q.prev_key.take().filter(|p| *p != key) {
                                self.cleanup(&prev);
                            }
                        }
                        Err(failure) => {
                            let (code, message, hint) = match &failure {
                                ToolFailure::NotFound { available } => (
                                    ErrorCode::ToolNotFound,
                                    format!("Query tool \"{tool}\" not found"),
                                    (!available.is_empty()).then(|| format!("Available tools: {}", available.join(", "))),
                                ),
                                ToolFailure::Mcp(text) => {
                                    (ErrorCode::McpError, format!("Query \"{tool}\" returned an error: {text}"), None)
                                }
                                ToolFailure::Failed(text) => {
                                    (ErrorCode::ToolError, format!("Query \"{tool}\" failed: {text}"), None)
                                }
                            };
                            let mut any = false;
                            for (sid, q) in &mut self.queries {
                                if q.key != key {
                                    continue;
                                }
                                let mut error = OpenUiError::new(ErrorSource::Query, code, message.clone());
                                error.statement_id = Some(sid.clone());
                                error.component = Some("Query".into());
                                error.tool_name = Some(tool.clone());
                                error.hint = hint.clone();
                                q.error = Some(error);
                                any = true;
                            }
                            if any && let Some(entry) = self.cache.get_mut(&key) {
                                entry.failed = true;
                            }
                        }
                    }
                }
                if let Some(entry) = self.cache.get_mut(&key) {
                    entry.in_flight = false;
                }
                self.changed = true;
                if current {
                    let q = self.query_mut(&statement_id).expect("query");
                    q.loading = false;
                    if q.needs_refetch {
                        q.needs_refetch = false;
                        let key = q.key.clone();
                        self.fetch(&key, &statement_id);
                    }
                }
                self.reevaluate_readers(env);
                Some(Finished::Query)
            }
            Pending::Mutation { statement_id, generation, tool } => {
                if self.disposed || generation != self.generation {
                    return Some(Finished::Mutation { statement_id, ok: None });
                }
                let m = self.mutation_mut(&statement_id)?;
                let ok = match outcome {
                    Ok(data) => {
                        let mut r = Obj::new();
                        r.insert("status", Value::str("success"));
                        r.insert("data", data);
                        m.result = Value::from(r);
                        m.error = None;
                        true
                    }
                    Err(failure) => {
                        let (code, message, text, hint) = match &failure {
                            ToolFailure::NotFound { available } => (
                                ErrorCode::ToolNotFound,
                                format!("Mutation tool \"{tool}\" not found"),
                                format!(
                                    "[openui] No handler for tool \"{tool}\". Available: {}",
                                    if available.is_empty() { "(none)".to_owned() } else { available.join(", ") }
                                ),
                                (!available.is_empty()).then(|| format!("Available tools: {}", available.join(", "))),
                            ),
                            ToolFailure::Mcp(t) => {
                                (ErrorCode::McpError, format!("Mutation \"{tool}\" returned an error: {t}"), t.clone(), None)
                            }
                            ToolFailure::Failed(t) => {
                                (ErrorCode::ToolError, format!("Mutation \"{tool}\" failed: {t}"), t.clone(), None)
                            }
                        };
                        let mut r = Obj::new();
                        r.insert("status", Value::str("error"));
                        r.insert("error", Value::from(text));
                        m.result = Value::from(r);
                        let mut error = OpenUiError::new(ErrorSource::Mutation, code, message);
                        error.statement_id = Some(statement_id.clone());
                        error.component = Some("Mutation".into());
                        error.tool_name = Some(tool);
                        error.hint = hint;
                        m.error = Some(error);
                        false
                    }
                };
                self.changed = true;
                Some(Finished::Mutation { statement_id, ok: Some(ok) })
            }
        }
    }

    /// Stops fetches and timers and drops mutations (the message left the screen); results stay cached.
    pub fn dispose(&mut self) {
        self.disposed = true;
        self.generation += 1;
        for (_, q) in &mut self.queries {
            q.refresh = 0.0;
            q.loading = false;
            q.needs_refetch = false;
        }
        self.mutations.clear();
        self.pending.clear();
        self.outbox.clear();
    }

    pub fn activate(&mut self) {
        self.disposed = false;
    }
}

fn status(s: &str) -> Value {
    let mut o = Obj::new();
    o.insert("status", Value::str(s));
    Value::from(o)
}

/// `{status: "idle"}`; after a tool change `{status: "idle", data: null, error: null}`.
fn idle(full: bool) -> Value {
    let mut o = Obj::new();
    o.insert("status", Value::str("idle"));
    if full {
        o.insert("data", Value::Null);
        o.insert("error", Value::Null);
    }
    Value::from(o)
}
