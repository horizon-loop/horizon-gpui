//! Evaluation of dynamic values against a surface's data model: data bindings (`{"@path"}`), function calls
//! (`{"@call"}`, local or routed to the agent), `formatString` templates, `@index`, check rules and actions.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::catalog::{Catalog, PROTOCOL_VERSION};
use crate::data_model::{lookup, resolve as resolve_path, segments};
use crate::error::{A2uiError, Result, code::INVALID_ACTION};
use crate::expression::{Expr, parse_template};
use crate::functions::{CallContext, Functions, checked_url, number, to_bool, to_text};
use crate::message::{ActionEvent, FunctionError, RendererMessage, check_metadata, now_iso8601};

/// Every catalog the renderer knows, by id.
pub type CatalogSet = BTreeMap<String, Arc<Catalog>>;

/// Where an expression is evaluated: the data context path and the indices of the enclosing list templates.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Scope {
    pub path: String,
    pub indices: Vec<usize>,
}

impl Scope {
    pub fn root() -> Scope {
        Scope { path: "/".into(), indices: Vec::new() }
    }

    /// The scope of item `index` of the list at `list_path` (an absolute pointer).
    pub fn item(&self, list_path: &str, index: usize) -> Scope {
        let mut indices = self.indices.clone();
        indices.push(index);
        Scope { path: format!("{}/{index}", list_path.trim_end_matches('/')), indices }
    }
}

/// Why an expression is evaluated. Only actions carry user activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A component property.
    Binding,
    /// A check rule condition.
    Check,
    /// An action the user triggered.
    Action,
}

/// A side effect a local function asked for; the host performs it (the GPUI layer opens URLs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    OpenUrl(String),
    /// A local function's write to the data model, applied when its action finishes.
    Write {
        surface_id: String,
        path: String,
        value: Value,
    },
}

/// Calls routed to the agent with `callAgentFunction`, per surface. Reactive calls (bindings, checks) with the same
/// catalog, name and arguments share one request and its answer; action calls always send a new request.
#[derive(Default)]
pub struct AgentCalls {
    next_id: Cell<u64>,
    in_flight: RefCell<HashMap<String, String>>,
    settled: RefCell<HashMap<String, std::result::Result<Value, (String, FunctionError)>>>,
    /// Call id → the sharing key (None for action calls).
    pending: RefCell<HashMap<String, Option<String>>>,
}

impl AgentCalls {
    fn next_call_id(&self, surface_id: &str) -> String {
        self.next_id.set(self.next_id.get() + 1);
        format!("{surface_id}-call-{}", self.next_id.get())
    }

    /// Records the agent's answer. Returns whether the call was pending here.
    pub fn settle(&self, function_call_id: &str, outcome: std::result::Result<Value, FunctionError>) -> bool {
        let Some(key) = self.pending.borrow_mut().remove(function_call_id) else { return false };
        if let Some(key) = key {
            self.in_flight.borrow_mut().remove(&key);
            let outcome = outcome.map_err(|error| (function_call_id.to_owned(), error));
            self.settled.borrow_mut().insert(key, outcome);
        }
        true
    }

    /// Forgets every pending call (surface deleted); late answers are then ignored.
    pub fn cancel(&self) {
        self.pending.borrow_mut().clear();
        self.in_flight.borrow_mut().clear();
    }

    pub fn is_pending(&self, function_call_id: &str) -> bool {
        self.pending.borrow().contains_key(function_call_id)
    }
}

/// Everything an evaluation reads, and the channels it writes to.
pub struct Env<'a> {
    pub surface_id: &'a str,
    pub data: &'a Value,
    pub catalogs: &'a CatalogSet,
    pub functions: &'a Functions,
    pub default_catalog: Option<&'a str>,
    /// Agent routing; `None` when the renderer cannot reach the agent.
    pub agent: Option<&'a AgentCalls>,
    pub outbox: Option<&'a RefCell<Vec<RendererMessage>>>,
    pub effects: Option<&'a RefCell<Vec<Effect>>>,
    /// Set when an evaluation returned a placeholder for an agent call still in flight.
    pub pending: Cell<bool>,
}

impl<'a> Env<'a> {
    /// An environment that only reads `data` (no agent, no effects).
    pub fn detached(
        data: &'a Value,
        catalogs: &'a CatalogSet,
        functions: &'a Functions,
        default_catalog: Option<&'a str>,
    ) -> Self {
        Env {
            surface_id: "",
            data,
            catalogs,
            functions,
            default_catalog,
            agent: None,
            outbox: None,
            effects: None,
            pending: Cell::new(false),
        }
    }

    /// Resolves a dynamic value: bindings and calls are evaluated, plain objects and arrays recursively, `@@key`
    /// unescapes to `@key`.
    pub fn resolve(&self, value: &Value, scope: &Scope, mode: Mode) -> Result<Value> {
        match value {
            Value::Object(object) => {
                if let Some(path) = object.get("@path") {
                    let path = path.as_str().ok_or_else(|| A2uiError::expression("@path must be a string"))?;
                    return self.read(path, scope);
                }
                if object.contains_key("@call") {
                    return self.call(object, scope, mode, None);
                }
                let mut out = Map::with_capacity(object.len());
                for (key, value) in object {
                    let key = match key.strip_prefix('@') {
                        Some(rest) if rest.starts_with('@') => rest.to_owned(),
                        Some(_) => return Err(A2uiError::expression(format!("Unknown directive '{key}'"))),
                        None => key.clone(),
                    };
                    out.insert(key, self.resolve(value, scope, mode)?);
                }
                Ok(Value::Object(out))
            }
            Value::Array(items) => {
                items.iter().map(|item| self.resolve(item, scope, mode)).collect::<Result<_>>().map(Value::Array)
            }
            other => Ok(other.clone()),
        }
    }

    /// The data at `path` (relative to the scope), `null` when absent.
    pub fn read(&self, path: &str, scope: &Scope) -> Result<Value> {
        let absolute = resolve_path(&scope.path, path);
        Ok(lookup(self.data, &segments(&absolute).map_err(|error| A2uiError::expression(error.message))?)
            .cloned()
            .unwrap_or(Value::Null))
    }

    /// Evaluates a `FunctionCall` object. `inherited` is the catalog of an enclosing `formatString` template.
    pub fn call(&self, call: &Map<String, Value>, scope: &Scope, mode: Mode, inherited: Option<&str>) -> Result<Value> {
        let name =
            call.get("@call").and_then(Value::as_str).ok_or_else(|| A2uiError::expression("@call must be a string"))?;
        let explicit = match call.get("catalogId") {
            None => None,
            Some(Value::String(id)) => Some(id.as_str()),
            Some(_) => return Err(A2uiError::validation("catalogId must be a string")),
        };
        let args = match call.get("args") {
            None => Map::new(),
            Some(Value::Object(args)) => {
                let mut resolved = Map::with_capacity(args.len());
                for (key, value) in args {
                    resolved.insert(key.clone(), self.resolve(value, scope, mode)?);
                }
                resolved
            }
            Some(_) => return Err(A2uiError::expression(format!("args of '{name}' must be an object"))),
        };
        self.invoke(name, explicit.or(inherited), &args, scope, mode)
    }

    /// The catalog a call or component resolves to: its own id, else the surface default.
    pub fn catalog(&self, explicit: Option<&str>, what: &str) -> Result<&'a Arc<Catalog>> {
        let id = match explicit.or(self.default_catalog) {
            Some(id) => id,
            None => {
                let message = format!("{what} has no catalogId and the surface has no default catalogId");
                return Err(A2uiError::catalog(message));
            }
        };
        match self.catalogs.get(id) {
            Some(catalog) if catalog.protocol_version == PROTOCOL_VERSION => Ok(catalog),
            _ => Err(A2uiError::catalog(format!("Catalog not found: {id}"))),
        }
    }

    fn invoke(
        &self,
        name: &str,
        catalog_id: Option<&str>,
        args: &Map<String, Value>,
        scope: &Scope,
        mode: Mode,
    ) -> Result<Value> {
        if let Some(system) = name.strip_prefix('@') {
            if system != "index" {
                return Err(A2uiError::expression(format!("Unknown system function '{name}'")));
            }
            let Some(index) = scope.indices.last() else {
                return Err(A2uiError::expression(
                    "@index function can only be evaluated inside a collection template iteration scope.",
                ));
            };
            let offset = args.get("offset").and_then(Value::as_f64).unwrap_or(0.0);
            return Ok(number(*index as f64 + offset));
        }
        let catalog = self.catalog(catalog_id, &format!("Function call '{name}'"))?;
        let def = catalog.function(name);
        if let Some(def) = def {
            if !def.allowed_callers.renderer_may_call() {
                return Err(A2uiError::expression(format!(
                    "Function '{name}' cannot be called by renderer (allowedCallers is agentOnly)"
                )));
            }
            if def.requires_user_activation && mode != Mode::Action {
                return Err(A2uiError::expression(format!("Function '{name}' requires user activation")));
            }
        }
        if def.is_some() && self.functions.has(name) {
            return match name {
                "formatString" => self.format_string(args, scope, mode, &catalog.id),
                "openUrl" => {
                    if let Some(url) = checked_url(args.get("url").unwrap_or(&Value::Null))?
                        && let Some(effects) = self.effects
                    {
                        effects.borrow_mut().push(Effect::OpenUrl(url));
                    }
                    Ok(Value::Null)
                }
                _ => {
                    let context = CallContext {
                        surface_id: self.surface_id,
                        data: self.data,
                        scope,
                        mode,
                        effects: self.effects,
                    };
                    (self.functions.get(name).expect("has"))(args, &context)
                }
            };
        }
        self.route_to_agent(name, &catalog.id, args, mode)
    }

    fn route_to_agent(&self, name: &str, catalog_id: &str, args: &Map<String, Value>, mode: Mode) -> Result<Value> {
        let (Some(agent), Some(outbox)) = (self.agent, self.outbox) else {
            return Err(A2uiError::expression(format!(
                "Function '{name}' is not available: it is not implemented by the renderer and no agent connection exists"
            )));
        };
        let call = json!({ "@call": name, "catalogId": catalog_id, "args": args });
        let send = |key: Option<String>| {
            let function_call_id = agent.next_call_id(self.surface_id);
            agent.pending.borrow_mut().insert(function_call_id.clone(), key);
            outbox.borrow_mut().push(RendererMessage::CallAgentFunction {
                surface_id: self.surface_id.to_owned(),
                function_call_id: function_call_id.clone(),
                call: call.clone(),
            });
            function_call_id
        };
        if mode == Mode::Action {
            send(None);
            return Ok(Value::Null);
        }
        let key = call.to_string();
        if let Some(outcome) = agent.settled.borrow().get(&key) {
            return outcome.clone().map_err(|(call_id, error)| {
                A2uiError::expression(format!("Agent function '{name}' failed: {} ({})", error.message, error.code))
                    .with_call(call_id)
            });
        }
        self.pending.set(true);
        if !agent.in_flight.borrow().contains_key(&key) {
            let function_call_id = send(Some(key.clone()));
            agent.in_flight.borrow_mut().insert(key, function_call_id);
        }
        Ok(Value::Null)
    }

    fn format_string(&self, args: &Map<String, Value>, scope: &Scope, mode: Mode, catalog_id: &str) -> Result<Value> {
        let template = match args.get("value") {
            Some(Value::String(template)) => template.clone(),
            Some(other) => return Ok(Value::String(to_text(other))),
            None => String::new(),
        };
        let mut out = String::new();
        for part in parse_template(&template)? {
            out.push_str(&to_text(&self.expr(&part, scope, mode, catalog_id)?));
        }
        Ok(Value::String(out))
    }

    fn expr(&self, expr: &Expr, scope: &Scope, mode: Mode, catalog_id: &str) -> Result<Value> {
        match expr {
            Expr::Literal(value) => Ok(value.clone()),
            Expr::Path(path) => self.read(path, scope),
            Expr::Call { name, args } => {
                let mut resolved = Map::with_capacity(args.len());
                for (key, value) in args {
                    resolved.insert(key.clone(), self.expr(value, scope, mode, catalog_id)?);
                }
                self.invoke(name, Some(catalog_id), &resolved, scope, mode)
            }
        }
    }

    /// Evaluates `@checks` rules into `ValidationResult` objects, one per rule.
    pub fn checks(&self, rules: &Value, scope: &Scope) -> Vec<Value> {
        let Some(rules) = rules.as_array() else { return Vec::new() };
        rules.iter().map(|rule| self.check(rule, scope)).collect()
    }

    fn check(&self, rule: &Value, scope: &Scope) -> Value {
        let fallback = rule.get("message").and_then(Value::as_str);
        let failed = |message: Option<&str>| {
            let mut result = json!({ "valid": false, "severity": "error" });
            if let Some(message) = message {
                result["message"] = message.into();
            }
            result
        };
        let Some(condition) = rule.get("condition") else { return failed(fallback) };
        let path_bound = condition.get("@path").is_some();
        self.pending.set(false);
        let outcome = self.resolve(condition, scope, Mode::Check);
        if self.pending.replace(false) {
            return json!({ "valid": true });
        }
        match outcome {
            Err(error) => failed(fallback.or(Some(&error.message))),
            Ok(Value::Object(mut result)) if result.get("valid").is_some_and(Value::is_boolean) => {
                if result["valid"] == Value::Bool(true) {
                    return Value::Object(result);
                }
                let own = result.get("message").and_then(Value::as_str).map(str::to_owned);
                let message =
                    if path_bound { own.or(fallback.map(str::to_owned)) } else { fallback.map(str::to_owned).or(own) };
                if let Some(message) = message {
                    result.insert("message".into(), message.into());
                }
                result.entry("severity").or_insert_with(|| "error".into());
                Value::Object(result)
            }
            Ok(value) if to_bool(&value) => json!({ "valid": true }),
            Ok(_) => failed(fallback),
        }
    }

    /// Runs an `Action` the user triggered on `source`. An `event` resolves its context and user message into an
    /// [`ActionEvent`] for the agent; a `functionCall` runs (locally or on the agent) and returns `None`.
    pub fn action(
        &self,
        action: &Value,
        source: &str,
        scope: &Scope,
        metadata: Option<Value>,
    ) -> Result<Option<ActionEvent>> {
        let invalid = |message: &str| A2uiError::validation(message).with_code(INVALID_ACTION);
        let object = action.as_object().ok_or_else(|| invalid("An action must be an object"))?;
        if let Some(metadata) = &metadata {
            check_metadata(metadata, "action metadata")?;
        }
        if let Some(call) = object.get("functionCall") {
            let call = call.as_object().ok_or_else(|| invalid("action.functionCall must be an object"))?;
            self.call(call, scope, Mode::Action, None)?;
            return Ok(None);
        }
        let event = object.get("event").and_then(Value::as_object).unwrap_or(object);
        let name = event.get("name").and_then(Value::as_str).ok_or_else(|| invalid("action.event.name is required"))?;
        let mut context = Map::new();
        if let Some(entries) = event.get("context").and_then(Value::as_object) {
            for (key, value) in entries {
                context.insert(key.clone(), self.resolve(value, scope, Mode::Action)?);
            }
        }
        let user_message = match event.get("userMessage") {
            None => None,
            Some(message @ (Value::String(_) | Value::Object(_))) => {
                Some(to_text(&self.resolve(message, scope, Mode::Action)?))
            }
            Some(_) => return Err(invalid("action.event.userMessage must be a DynamicString")),
        };
        Ok(Some(ActionEvent {
            name: name.to_owned(),
            surface_id: self.surface_id.to_owned(),
            source_component_id: source.to_owned(),
            timestamp: now_iso8601(),
            user_message,
            context,
            metadata,
        }))
    }
}
