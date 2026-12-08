//! One OpenUI Lang message's runtime without a UI toolkit (lang-core `runtime/renderer`, react-lang's
//! `useOpenUIState`): its text, parse, state, forms, queries, actions and errors. [`crate::OpenUiSession`] wraps it
//! for GPUI; a test or another toolkit drives it directly.
//!
//! Text goes in with [`Runtime::update`] (the whole message so far) or [`Runtime::append`] and [`Runtime::finish`].
//! Every change parses (one streaming parse) and evaluates the root against the state; once the stream has ended,
//! queries run and errors are reported. What the host must act on comes out of the `take_*` methods: tool calls to
//! run ([`Runtime::take_calls`], answered with [`Runtime::complete_call`]), action events, the state after a user
//! edit, and error lists.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use serde_json::Value as Json;

use crate::lang::error::{ErrorCode, ErrorSource};
use crate::lang::evaluator::{EvalContext, Tree, binding_value, evaluate, evaluate_root};
use crate::lang::queries::{Env, Finished, QueryManager, ToolCall, ToolFailure};
use crate::lang::{Assign, Element, Library, Obj, OpenUiError, ParseResult, Step, Store, StreamParser, Value};

/// An action for the host (lang-core `ActionEvent`): `continue_conversation`, `open_url`, or a custom action's name.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionEvent {
    /// The event type.
    pub kind: String,
    pub params: Json,
    /// What the user said: the message of `@ToAssistant`, a press's label, `""` for other steps.
    pub human_friendly_message: String,
    /// The form the press came from: `{form: fields}`, or the whole state outside a form.
    pub form_state: Option<Json>,
    pub form_name: Option<String>,
}

impl ActionEvent {
    /// The event as lang-core's JSON object.
    pub fn to_json(&self) -> Json {
        let mut o = serde_json::json!({
            "type": self.kind, "params": self.params, "humanFriendlyMessage": self.human_friendly_message,
        });
        if let Some(state) = &self.form_state {
            o["formState"] = state.clone();
        }
        if let Some(name) = &self.form_name {
            o["formName"] = Json::String(name.clone());
        }
        o
    }
}

/// A plan waiting on a mutation's answer.
struct Suspended {
    call: u64,
    steps: Vec<Step>,
    next: usize,
    form: Option<String>,
    generation: u64,
}

/// The runtime of one message.
pub struct Runtime {
    library: Library,
    parser: StreamParser,
    streaming: bool,
    ended: bool,
    result: Option<Rc<ParseResult>>,
    store: Store,
    persisted: Obj,
    declarations: Option<Obj>,
    queries: QueryManager,
    root: Option<Rc<Element>>,
    eval_errors: Vec<OpenUiError>,
    touched: HashSet<String>,
    events: Vec<ActionEvent>,
    state_changed: bool,
    /// The last error list reported, as JSON ("" before the first and while streaming).
    reported: String,
    errors_out: Option<Vec<OpenUiError>>,
    errors: Vec<OpenUiError>,
    plans: Vec<Suspended>,
    generation: u64,
    active: bool,
    revision: u64,
    /// The last [`Runtime::update`] call's text and flag.
    last: Option<(String, bool)>,
}

impl Runtime {
    /// A runtime for `library`; `has_tools`: a host runs `Query` and `Mutation` tools (without, queries read their
    /// defaults and mutations do not run).
    pub fn new(library: Library, has_tools: bool) -> Runtime {
        Runtime {
            parser: StreamParser::new(library.clone()),
            library,
            streaming: true,
            ended: false,
            result: None,
            store: Store::default(),
            persisted: Obj::new(),
            declarations: None,
            queries: QueryManager::new(has_tools),
            root: None,
            eval_errors: Vec::new(),
            touched: HashSet::new(),
            events: Vec::new(),
            state_changed: false,
            reported: String::new(),
            errors_out: None,
            errors: Vec::new(),
            plans: Vec::new(),
            generation: 0,
            active: true,
            revision: 0,
            last: None,
        }
    }

    /// Restores a state saved earlier: `$` keys are bindings, the rest form fields.
    pub fn restore(&mut self, state: &Obj) {
        for (key, value) in state.iter() {
            if key.starts_with('$') {
                self.persisted.insert(key.clone(), value.clone());
            } else {
                self.store.set(key, value.clone(), false);
            }
        }
        self.refresh();
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    /// The evaluated root; none before the first statement.
    pub fn root(&self) -> Option<&Rc<Element>> {
        self.root.as_ref()
    }

    /// The last parse.
    pub fn result(&self) -> Option<&ParseResult> {
        self.result.as_deref()
    }

    /// The message is still streaming: queries wait and nothing is reported.
    pub fn is_streaming(&self) -> bool {
        self.streaming
    }

    /// The text so far.
    pub fn text(&self) -> &str {
        self.parser.text()
    }

    /// The state (lang-core store snapshot): to persist and pass back to [`Runtime::restore`].
    pub fn state(&self) -> &Obj {
        self.store.snapshot()
    }

    /// The last error list reported (empty while streaming).
    pub fn errors(&self) -> &[OpenUiError] {
        &self.errors
    }

    /// A query is loading.
    pub fn is_query_loading(&self) -> bool {
        self.queries.is_loading()
    }

    /// Bumped on every change a view draws.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The whole message so far: appended when it extends the text, replacing it otherwise; the stream ends when
    /// `streaming` is false.
    pub fn update(&mut self, text: &str, streaming: bool) {
        if self.parser.text() == text && self.last.as_ref().is_some_and(|(t, s)| t == text && *s == streaming) {
            return;
        }
        self.last = Some((text.to_owned(), streaming));
        let have = self.parser.text().len();
        if text.starts_with(self.parser.text()) && (have > 0 || self.result.is_none()) {
            if text.len() > have {
                self.append(&text[have..]);
            }
            if !streaming {
                self.finish();
            }
            return;
        }
        self.replace(text, streaming);
    }

    /// Appends a chunk and parses.
    pub fn append(&mut self, delta: &str) {
        if delta.is_empty() {
            return;
        }
        self.ended = false;
        self.streaming = true;
        self.result = Some(Rc::new(self.parser.push(delta, false)));
        self.refresh();
    }

    /// Ends the stream: queries run and errors are reported.
    pub fn finish(&mut self) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.streaming = false;
        self.result = Some(Rc::new(self.parser.result(true)));
        self.refresh();
    }

    /// `text` replaces the message (an edit, a regenerated reply): the state and query results carry over, running
    /// plans stop, validation marks are dropped.
    pub fn replace(&mut self, text: &str, streaming: bool) {
        self.generation += 1;
        self.plans.clear();
        self.touched.clear();
        self.parser = StreamParser::new(self.library.clone());
        self.streaming = streaming;
        self.ended = !streaming;
        self.result = Some(Rc::new(self.parser.set(text, !streaming)));
        self.refresh();
    }

    /// A new tool provider (or none): every cached result is dropped and queries run again.
    pub fn set_tools(&mut self, has_tools: bool) {
        self.queries.reset(has_tools);
        self.refresh();
    }

    /// Stops queries, polling and plans; the state and cached results stay.
    pub fn deactivate(&mut self) {
        if !self.active {
            return;
        }
        self.active = false;
        self.generation += 1;
        self.plans.clear();
        self.queries.dispose();
    }

    /// Resumes after [`Runtime::deactivate`].
    pub fn activate(&mut self) {
        if self.active {
            return;
        }
        self.active = true;
        self.queries.activate();
        self.refresh();
    }

    fn get_state(store: &Store, name: &str) -> Value {
        match store.get(name) {
            // A form field `{value, componentType}` reads as its value.
            Some(Value::Obj(o)) if o.contains_key("value") => o.get("value").cloned().unwrap_or_default(),
            Some(v) => v.clone(),
            None => Value::Undefined,
        }
    }

    /// Evaluates the program and syncs queries and errors.
    fn refresh(&mut self) {
        let rounds = 2 + self.result.as_ref().map_or(0, |r| r.queries.len());
        for _ in 0..rounds {
            self.pass();
            if !self.queries.take_changed() {
                break;
            }
        }
        self.publish_errors();
        self.revision += 1;
    }

    fn pass(&mut self) {
        let Some(result) = self.result.clone() else {
            self.root = None;
            return;
        };
        if self.declarations.as_ref() != Some(&result.state) {
            self.store.initialize(&result.state, &self.persisted);
            self.declarations = Some(result.state.clone());
        }
        let errors = RefCell::new(Vec::new());
        let store = &self.store;
        let queries = &self.queries;
        let get = |name: &str| Self::get_state(store, name);
        let resolve = |name: &str| queries.resolve(name);
        let functions = self.library.functions();
        let cx = EvalContext {
            get_state: &get,
            resolve_ref: &resolve,
            extra_scope: None,
            functions: Some(functions),
            actions: self.library.actions(),
            report_error: None,
        };
        let tree = Tree { cx, library: &self.library, errors: &errors };
        self.root = evaluate_root(result.root.as_ref(), result.root_expression.as_ref(), &tree);
        self.eval_errors = errors.into_inner();
        if self.streaming || !self.active {
            return;
        }
        let tools: Vec<(String, String)> = result
            .mutations
            .iter()
            .map(|m| {
                let tool = match m.tool.as_ref().map(|t| evaluate(t, &cx, None)) {
                    Some(Value::Str(s)) => s.to_string(),
                    Some(other) => other.js_string(),
                    None => String::new(),
                };
                (m.statement_id.clone(), tool)
            })
            .collect();
        let get = |name: &str| Self::get_state(&self.store, name);
        let env = Env { get_state: &get, functions: Some(self.library.functions()), actions: self.library.actions() };
        self.queries.evaluate_statements(&result.queries, &env);
        self.queries.register_mutations(&tools);
    }

    /// lang-core's error report: nothing while streaming (one empty list if errors were reported), else every error
    /// once the list changes.
    fn publish_errors(&mut self) {
        if self.streaming {
            if !self.reported.is_empty() {
                self.reported.clear();
                self.errors.clear();
                self.errors_out = Some(Vec::new());
            }
            return;
        }
        let mut list = Vec::new();
        if !self.parser.text().trim().is_empty() && self.result.as_ref().is_none_or(|r| r.meta.statement_count == 0) {
            let mut error =
                OpenUiError::new(ErrorSource::Parser, ErrorCode::ParseFailed, "Response could not be parsed as valid openui-lang");
            error.hint = Some(format!(
                "The entire response must be valid openui-lang code starting with root = {}(...)",
                self.library.root().unwrap_or("Root")
            ));
            list.push(error);
        }
        if let Some(r) = &self.result {
            list.extend(r.meta.errors.iter().map(|e| enrich(e.clone(), &self.library)));
        }
        list.extend(self.eval_errors.iter().cloned());
        list.extend(self.queries.errors());
        let key = Json::Array(list.iter().map(OpenUiError::to_json).collect()).to_string();
        if key == self.reported {
            return;
        }
        self.reported = key;
        self.errors = list.clone();
        self.errors_out = Some(list);
    }

    fn context<'a>(&'a self, get: &'a dyn Fn(&str) -> Value, resolve: &'a dyn Fn(&str) -> Value) -> EvalContext<'a> {
        EvalContext {
            get_state: get,
            resolve_ref: resolve,
            extra_scope: None,
            functions: Some(self.library.functions()),
            actions: self.library.actions(),
            report_error: None,
        }
    }

    /// Evaluates `ast` against the current state and results.
    pub fn evaluate(&self, ast: &crate::lang::Ast) -> Value {
        let get = |name: &str| Self::get_state(&self.store, name);
        let resolve = |name: &str| self.queries.resolve(name);
        evaluate(ast, &self.context(&get, &resolve), None)
    }

    fn set_state(&mut self, key: &str, value: Value, pristine: bool) {
        if self.store.set(key, value, pristine) {
            // The user's value wins from now on over a restored one.
            self.persisted.remove(key);
            self.state_changed = true;
        }
    }

    // ---- What views read and write ----

    /// A `$variable` as stored.
    pub fn variable(&self, name: &str) -> Option<&Value> {
        self.store.get(name)
    }

    /// A named field's value in `form` (page level without one): react-lang `getFieldValue`.
    pub fn field(&self, form: Option<&str>, name: &str) -> Option<Value> {
        let unwrap = |v: &Value| match v {
            Value::Obj(o) if o.contains_key("value") => o.get("value").cloned().unwrap_or_default(),
            other => other.clone(),
        };
        match form {
            None => self.store.get(name).map(unwrap),
            Some(form) => match self.store.get(form) {
                Some(Value::Obj(fields)) => fields.get(name).map(unwrap),
                _ => None,
            },
        }
    }

    /// The user's input for a named field (react-lang `setFieldValue`): stored as `{value, componentType}`.
    pub fn set_field(&mut self, form: Option<&str>, component_type: Option<&str>, name: &str, value: Value) {
        let mut wrapped = Obj::new();
        wrapped.insert("value", value);
        if let Some(t) = component_type {
            wrapped.insert("componentType", Value::str(t));
        }
        match form {
            None => self.set_state(name, Value::from(wrapped), false),
            Some(form) => {
                let mut data = match self.store.get(form) {
                    Some(Value::Obj(o)) => (**o).clone(),
                    _ => Obj::new(),
                };
                data.insert(name, Value::from(wrapped));
                self.set_state(form, Value::from(data), false);
            }
        }
        self.refresh();
    }

    /// The user's input through a binding (`$name = $value`).
    pub fn write_binding(&mut self, assign: &Assign, input: Value) {
        let get = |name: &str| Self::get_state(&self.store, name);
        let resolve = |name: &str| self.queries.resolve(name);
        let value = binding_value(assign, input, &self.context(&get, &resolve));
        self.set_state(&assign.target.clone(), value, false);
        self.refresh();
    }

    /// Marks a field the user changed: its validation rules show from now on.
    pub fn touch(&mut self, field: &str) {
        if self.touched.insert(field.to_owned()) {
            self.revision += 1;
        }
    }

    pub fn is_touched(&self, field: &str) -> bool {
        self.touched.contains(field)
    }

    fn form_payload(&self, form: Option<&str>) -> Json {
        if let Some(form) = form
            && let Some(Value::Obj(raw)) = self.store.get(form)
        {
            let mut o = serde_json::Map::new();
            o.insert(form.to_owned(), raw.to_json());
            return Json::Object(o);
        }
        self.store.snapshot().to_json()
    }

    fn event(&mut self, kind: &str, params: Json, message: String, form: Option<&str>) {
        self.events.push(ActionEvent {
            kind: kind.to_owned(),
            params,
            human_friendly_message: message,
            form_state: Some(self.form_payload(form)),
            form_name: form.map(str::to_owned),
        });
    }

    /// A press (lang-core `triggerAction(label, formName, action)`): the action's plan runs step by step; a legacy
    /// `{type, params}` object is sent as it is; without an action the label goes to the assistant.
    pub fn press(&mut self, label: &str, action: Option<&Value>, form: Option<&str>) {
        let action = action.filter(|a| !a.is_nullish());
        let steps: Option<Vec<Step>> = match action {
            Some(Value::Plan(plan)) => Some(plan.steps.clone()),
            Some(v @ Value::Obj(o)) if o.contains_key("steps") => {
                Some(v.get("steps").as_array().map(|s| s.iter().cloned().map(Step::Data).collect()).unwrap_or_default())
            }
            _ => None,
        };
        match (action, steps) {
            (_, Some(steps)) => self.run_steps(steps, 0, form.map(str::to_owned), self.generation),
            (Some(legacy), None) => {
                let kind = match legacy.get("type") {
                    v if v.truthy() => v.js_string(),
                    _ => "continue_conversation".to_owned(),
                };
                if self.library.actions().is_some_and(|a| a.contains_key(&kind)) {
                    return;
                }
                let mut params = match legacy.get("params") {
                    Value::Obj(o) => o.to_json(),
                    _ => Json::Object(serde_json::Map::new()),
                };
                for key in ["url", "context"] {
                    let v = legacy.get(key);
                    if v.truthy() {
                        params[key] = v.to_json();
                    }
                }
                self.event(&kind, params, label.to_owned(), form);
            }
            (None, None) => {
                self.event("continue_conversation", Json::Object(serde_json::Map::new()), label.to_owned(), form);
            }
        }
        self.refresh();
    }

    fn run_steps(&mut self, steps: Vec<Step>, start: usize, form: Option<String>, generation: u64) {
        if generation != self.generation || !self.active {
            return;
        }
        let form_ref = form.as_deref();
        for (i, step) in steps.iter().enumerate().skip(start) {
            let step = match step {
                Step::Data(data) => match data_step(data) {
                    Some(s) => s,
                    None => continue,
                },
                other => other.clone(),
            };
            match step {
                Step::Run { statement_id, ref_type: crate::lang::RefType::Mutation } => {
                    let args = self
                        .result
                        .as_ref()
                        .and_then(|r| r.mutations.iter().find(|m| m.statement_id == statement_id))
                        .and_then(|m| m.args.clone())
                        .map_or_else(|| Value::from(Obj::new()), |a| self.evaluate(&a));
                    // The plan waits for the answer; a mutation that cannot run stops it.
                    if let Some(call) = self.queries.fire_mutation(&statement_id, args) {
                        self.plans.push(Suspended { call, steps, next: i + 1, form, generation });
                    }
                    return;
                }
                Step::Run { statement_id, .. } => self.queries.invalidate(&[statement_id]),
                Step::ToAssistant { message, context } => {
                    let params = match context {
                        Some(c) => serde_json::json!({ "context": c.to_json() }),
                        None => Json::Object(serde_json::Map::new()),
                    };
                    self.event("continue_conversation", params, message, form_ref);
                }
                Step::OpenUrl { url } => self.event("open_url", serde_json::json!({ "url": url }), String::new(), form_ref),
                Step::Custom { name, params } => self.event(&name, params.to_json(), String::new(), form_ref),
                Step::Set { target, value } => {
                    let v = self.evaluate(&value);
                    self.set_state(&target, v, false);
                }
                Step::Reset { targets } => {
                    for target in targets {
                        let default =
                            self.result.as_ref().and_then(|r| r.state.get(&target).cloned()).unwrap_or(Value::Null);
                        let default = if default.is_nullish() { Value::Null } else { default };
                        self.set_state(&target, default, true);
                    }
                }
                Step::Data(_) => {}
            }
        }
    }

    // ---- Tools ----

    /// The tool calls to run.
    pub fn take_calls(&mut self) -> Vec<ToolCall> {
        self.queries.take_calls()
    }

    /// The answer to tool call `id`: query readers update, a plan waiting on a mutation continues or stops.
    pub fn complete_call(&mut self, id: u64, outcome: Result<Value, ToolFailure>) {
        let get = |name: &str| Self::get_state(&self.store, name);
        let env = Env { get_state: &get, functions: Some(self.library.functions()), actions: self.library.actions() };
        let finished = self.queries.complete(id, outcome, &env);
        if let Some(Finished::Mutation { ok, .. }) = finished
            && let Some(at) = self.plans.iter().position(|p| p.call == id)
        {
            let plan = self.plans.remove(at);
            if ok == Some(true) {
                self.run_steps(plan.steps, plan.next, plan.form, plan.generation);
            }
        }
        self.refresh();
    }

    /// The queries that poll, with their interval in seconds.
    pub fn polling(&self) -> Vec<(String, f64)> {
        self.queries.polling()
    }

    /// A polling tick of query `id`.
    pub fn poll(&mut self, id: &str) {
        self.queries.poll(id);
    }

    /// Fetches the failed queries again.
    pub fn retry_queries(&mut self) {
        if self.streaming {
            return;
        }
        let failed = self.queries.failed();
        if !failed.is_empty() {
            self.queries.invalidate(&failed);
        }
    }

    // ---- What the host receives ----

    /// The action events since the last call, in order.
    pub fn take_events(&mut self) -> Vec<ActionEvent> {
        std::mem::take(&mut self.events)
    }

    /// The state, when a user edit or a `@Set` / `@Reset` changed it since the last call.
    pub fn take_state_update(&mut self) -> Option<Obj> {
        std::mem::take(&mut self.state_changed).then(|| self.store.snapshot().clone())
    }

    /// The error list, when it changed since the last call (an empty list when a new stream began).
    pub fn take_errors(&mut self) -> Option<Vec<OpenUiError>> {
        self.errors_out.take()
    }
}

/// A parser error as the error report lists it (lang-core `enrichErrors`): no empty path, and a hint for the model.
fn enrich(mut error: OpenUiError, library: &Library) -> OpenUiError {
    error.path = error.path.filter(|p| !p.is_empty());
    let component = error.component.clone().unwrap_or_default();
    error.hint = match error.code {
        ErrorCode::UnknownComponent if !library.component_names().is_empty() => {
            Some(format!("Available components: {}", library.component_names().join(", ")))
        }
        ErrorCode::MissingRequired | ErrorCode::NullRequired => {
            let def = library.schema().get("$defs").and_then(|d| d.get(&component));
            def.and_then(|d| d.get("properties")).and_then(Json::as_object).map(|props| {
                let required: Vec<&str> = def
                    .and_then(|d| d.get("required"))
                    .and_then(Json::as_array)
                    .map(|r| r.iter().filter_map(Json::as_str).collect())
                    .unwrap_or_default();
                let params: Vec<String> = props
                    .keys()
                    .map(|k| if required.contains(&k.as_str()) { format!("{k}*") } else { k.clone() })
                    .collect();
                format!("Signature: {component}({}) — * marks required", params.join(", "))
            })
        }
        ErrorCode::InlineReserved => Some(format!("Declare as a top-level statement: myVar = {component}(...)")),
        _ => error.hint,
    };
    error
}

/// A step object read from data, by its `type`.
fn data_step(data: &Value) -> Option<Step> {
    let text = |key: &str| match data.get(key) {
        Value::Str(s) => s.to_string(),
        Value::Undefined | Value::Null => String::new(),
        other => other.js_string(),
    };
    match data.get("type").as_str()? {
        "continue_conversation" => Some(Step::ToAssistant {
            message: text("message"),
            context: Some(data.get("context")).filter(|c| !matches!(c, Value::Undefined)),
        }),
        "open_url" => Some(Step::OpenUrl { url: text("url") }),
        "custom_action" => None,
        "reset" => Some(Step::Reset {
            targets: data.get("targets").as_array().unwrap_or(&[]).iter().filter_map(|t| t.as_str()).map(str::to_owned).collect(),
        }),
        "run" => Some(Step::Run {
            statement_id: text("statementId"),
            ref_type: if data.get("refType").as_str() == Some("mutation") {
                crate::lang::RefType::Mutation
            } else {
                crate::lang::RefType::Query
            },
        }),
        "set" => match data.get("valueAST") {
            Value::Ast(ast) => Some(Step::Set { target: text("target"), value: ast }),
            _ => None,
        },
        _ => None,
    }
}
