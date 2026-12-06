//! Resolution of one component instance: its dynamic properties against the data model in its scope, its checks,
//! its accessibility attributes, and the children its `ChildList`s expand to (templates repeat per list item).

use serde_json::{Map, Value};

use crate::catalog::{ComponentDef, DynKind};
use crate::error::A2uiError;
use crate::eval::{Env, Mode, Scope};
use crate::functions::{to_bool, to_number, to_text};

/// Component keys that belong to the envelope, not to the component's own properties.
pub const ENVELOPE_KEYS: [&str; 6] = ["id", "component", "@catalogId", "@accessibility", "@metadata", "@checks"];

/// Resolved `@accessibility`, with defaults inferred from the component when not given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accessibility {
    pub label: Option<String>,
    pub description: Option<String>,
    /// `off`, `polite` or `assertive`.
    pub live: Option<String>,
    pub hidden: bool,
}

/// One resolved component instance.
#[derive(Clone, Debug, Default)]
pub struct Resolved {
    /// Properties with bindings and calls evaluated (actions and child references kept as written).
    pub props: Map<String, Value>,
    /// One `ValidationResult` per `@checks` rule, in order.
    pub checks: Vec<Value>,
    pub a11y: Accessibility,
    /// Evaluation failures; the failing properties resolved to `null`.
    pub errors: Vec<A2uiError>,
}

impl Resolved {
    /// No check failed with severity `error` (warnings and infos do not block).
    pub fn is_valid(&self) -> bool {
        self.checks.iter().all(|check| {
            check.get("valid") == Some(&Value::Bool(true))
                || check.get("severity").and_then(Value::as_str).is_some_and(|severity| severity != "error")
        })
    }

    /// Messages of the failed checks with severity `error` (what blocks the component).
    pub fn messages(&self) -> Vec<String> {
        self.failed("error")
    }

    /// Messages of failed checks with severity `warning` or `info`.
    pub fn notices(&self) -> Vec<String> {
        let mut notices = self.failed("warning");
        notices.extend(self.failed("info"));
        notices
    }

    fn failed(&self, severity: &str) -> Vec<String> {
        self.checks
            .iter()
            .filter(|check| check.get("valid") != Some(&Value::Bool(true)))
            .filter(|check| check.get("severity").and_then(Value::as_str).unwrap_or("error") == severity)
            .filter_map(|check| check.get("message").and_then(Value::as_str).map(str::to_owned))
            .collect()
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.props.get(key).and_then(Value::as_str)
    }

    /// A property as display text (`""` when absent).
    pub fn text(&self, key: &str) -> String {
        self.props.get(key).map(to_text).unwrap_or_default()
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.props.get(key).and_then(to_number)
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.props.get(key).filter(|value| !value.is_null()).map(to_bool)
    }
}

/// Resolves `component` (a component object) in `scope`. `def` drives coercion and tells actions and references
/// apart; without it every property is resolved as a `DynamicValue`.
pub fn resolve_component(
    env: &Env,
    def: Option<&ComponentDef>,
    component: &Map<String, Value>,
    scope: &Scope,
) -> Resolved {
    let mut resolved = Resolved::default();
    for (key, value) in component {
        if ENVELOPE_KEYS.contains(&key.as_str()) {
            continue;
        }
        let kept = def.is_some_and(|def| {
            def.actions.contains(key)
                || def.refs.iter().any(|path| matches!(path.steps.first(), Some(crate::catalog::RefStep::Key(k)) if k == key && path.steps.len() == 1))
        }) || (def.is_none() && is_action(value));
        if kept {
            resolved.props.insert(key.clone(), value.clone());
            continue;
        }
        let value = match env.resolve(value, scope, Mode::Binding) {
            Ok(value) => coerce(value, def.and_then(|def| def.dynamic.get(key)).copied()),
            Err(error) => {
                resolved.errors.push(error);
                Value::Null
            }
        };
        resolved.props.insert(key.clone(), value);
    }
    if let Some(rules) = component.get("@checks") {
        resolved.checks = env.checks(rules, scope);
    }
    resolved.a11y = accessibility(env, component.get("@accessibility"), scope, &mut resolved.errors);
    resolved
}

/// `{"event": ..}` or `{"functionCall": ..}`.
pub fn is_action(value: &Value) -> bool {
    value.as_object().is_some_and(|object| {
        object.len() == 1
            && (object.get("event").is_some_and(Value::is_object)
                || object.get("functionCall").is_some_and(Value::is_object))
    })
}

fn coerce(value: Value, kind: Option<DynKind>) -> Value {
    match (kind, value) {
        (_, Value::Null) => Value::Null,
        // Numbers become text; other values pass, as in the reference binders.
        (Some(DynKind::String), Value::Number(number)) => Value::String(to_text(&Value::Number(number))),
        (Some(DynKind::Boolean), value) => Value::Bool(to_bool(&value)),
        (Some(DynKind::Number), value) => to_number(&value).map_or(Value::Null, crate::functions::number),
        (Some(DynKind::StringList), Value::Array(items)) => {
            Value::Array(items.iter().map(|item| Value::String(to_text(item))).collect())
        }
        (_, value) => value,
    }
}

fn accessibility(env: &Env, attributes: Option<&Value>, scope: &Scope, errors: &mut Vec<A2uiError>) -> Accessibility {
    let Some(attributes) = attributes.and_then(Value::as_object) else { return Accessibility::default() };
    let mut text = |key: &str| {
        let value = attributes.get(key)?;
        match env.resolve(value, scope, Mode::Binding) {
            Ok(Value::Null) => None,
            Ok(value) => Some(to_text(&value)),
            Err(error) => {
                errors.push(error);
                None
            }
        }
    };
    let label = text("label");
    let description = text("description");
    let hidden = attributes
        .get("hidden")
        .is_some_and(|hidden| env.resolve(hidden, scope, Mode::Binding).is_ok_and(|v| to_bool(&v)));
    Accessibility {
        label,
        description,
        live: attributes.get("live").and_then(Value::as_str).map(str::to_owned),
        hidden,
    }
}

/// The instances a `ChildList` (or a single id) stands for: ids in the same scope, or the template once per item of
/// the bound list, each in the item's scope.
pub fn expand_children(env: &Env, list: &Value, scope: &Scope) -> Vec<(String, Scope)> {
    match list {
        Value::String(id) => vec![(id.clone(), scope.clone())],
        Value::Array(ids) => ids.iter().filter_map(Value::as_str).map(|id| (id.to_owned(), scope.clone())).collect(),
        Value::Object(template) => {
            let (Some(id), Some(path)) =
                (template.get("componentId").and_then(Value::as_str), template.get("path").and_then(Value::as_str))
            else {
                return Vec::new();
            };
            let absolute = crate::data_model::resolve(&scope.path, path);
            match env.read(&absolute, scope) {
                Ok(Value::Array(items)) => {
                    (0..items.len()).map(|index| (id.to_owned(), scope.item(&absolute, index))).collect()
                }
                Ok(Value::Object(items)) => items
                    .keys()
                    .enumerate()
                    .map(|(index, key)| {
                        let mut item = scope.item(&absolute, index);
                        item.path =
                            format!("{}/{}", absolute.trim_end_matches('/'), key.replace('~', "~0").replace('/', "~1"));
                        (id.to_owned(), item)
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// The id of an instance: the component id plus `_<index>` per enclosing template (`row_0`, `cell_2_1`).
pub fn instance_key(id: &str, scope: &Scope) -> String {
    scope.indices.iter().fold(id.to_owned(), |key, index| format!("{key}_{index}"))
}

/// Unescapes `@@key` → `@key` in plain objects (the stored form of literal `@` keys), leaving bindings and calls.
pub fn unescape(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(key, value)| {
                    (key.strip_prefix("@@").map_or_else(|| key.clone(), |rest| format!("@{rest}")), unescape(value))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(unescape).collect()),
        other => other.clone(),
    }
}
