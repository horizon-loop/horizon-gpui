//! Schema checks of materialized values, and the messages of validation errors (lang-core `parser/validation.ts`).

use serde_json::{Map, Value as Json};

use super::builtins::ParamDef;
use super::error::{ErrorCode, ErrorSource, OpenUiError};
use super::library::Catalog;
use super::value::{Element, Obj, Value};

/// What a check reports into: the errors, the statement they name, and whether the input is still streaming.
pub struct Checks<'a> {
    pub cat: Option<&'a Catalog>,
    pub errors: Vec<OpenUiError>,
    pub partial: bool,
    pub statement: Option<String>,
}

impl<'a> Checks<'a> {
    pub fn new(cat: Option<&'a Catalog>, partial: bool) -> Self {
        Checks { cat, errors: Vec::new(), partial, statement: None }
    }
}

/// A structured validation issue; its message comes from [`message`].
pub enum Issue<'a> {
    TypeMismatch { expected: String, actual: String },
    MissingRequired { signature: Option<String> },
    NullRequired { signature: Option<String> },
    UnknownComponent { available: Vec<String> },
    InlineReserved,
    ExcessArgs { declared: usize, got: usize },
    UnknownFunction,
    QueryCycle { cycle: &'a [String] },
    NoRoot { reason: NoRootReason },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoRootReason {
    Missing,
    NotComponent,
    Fallback,
}

fn message(component: &str, path: &str, issue: &Issue) -> String {
    let sig = |s: &Option<String>| s.as_ref().map(|s| format!(" — signature: {s}")).unwrap_or_default();
    match issue {
        Issue::TypeMismatch { expected, actual } => format!("field \"{path}\" expects {expected} but got {actual}"),
        Issue::MissingRequired { signature } => format!("missing required field \"{path}\"{}", sig(signature)),
        Issue::NullRequired { signature } => format!("required field \"{path}\" cannot be null{}", sig(signature)),
        Issue::UnknownComponent { available } => format!(
            "Unknown component \"{component}\" — not found in catalog or builtins{}",
            if available.is_empty() { String::new() } else { format!(". Available components: {}", available.join(", ")) }
        ),
        Issue::InlineReserved => {
            format!("{component}() must be declared as a top-level statement, not used inline as a value")
        }
        Issue::ExcessArgs { declared, got } => {
            format!("{component} takes {declared} arg(s), got {got} ({} excess dropped)", got - declared)
        }
        Issue::UnknownFunction => {
            format!("Unknown function \"@{component}\": not a built-in or action step. The call evaluates to null")
        }
        Issue::QueryCycle { cycle } => format!(
            "Queries {} read each other's results, so none of them can run first. They do not run",
            cycle.join(", ")
        ),
        Issue::NoRoot { reason } => match reason {
            NoRootReason::NotComponent => "root does not evaluate to a component".into(),
            NoRootReason::Fallback => {
                format!("No root statement. Rendering the first statement that calls the root component {component}")
            }
            NoRootReason::Missing if component.is_empty() => "No root statement".into(),
            NoRootReason::Missing => {
                format!("No root statement, and no statement calls the root component {component}")
            }
        },
    }
}

fn code(issue: &Issue) -> ErrorCode {
    match issue {
        Issue::TypeMismatch { .. } => ErrorCode::TypeMismatch,
        Issue::MissingRequired { .. } => ErrorCode::MissingRequired,
        Issue::NullRequired { .. } => ErrorCode::NullRequired,
        Issue::UnknownComponent { .. } => ErrorCode::UnknownComponent,
        Issue::InlineReserved => ErrorCode::InlineReserved,
        Issue::ExcessArgs { .. } => ErrorCode::ExcessArgs,
        Issue::UnknownFunction => ErrorCode::UnknownFunction,
        Issue::QueryCycle { .. } => ErrorCode::QueryCycle,
        Issue::NoRoot { .. } => ErrorCode::NoRoot,
    }
}

impl Checks<'_> {
    /// Appends a validation error (lang-core `pushValidationIssue`).
    pub fn push(&mut self, component: &str, path: &str, issue: Issue) {
        let mut error = OpenUiError::new(ErrorSource::Parser, code(&issue), message(component, path, &issue));
        error.component = Some(component.to_owned());
        error.path = Some(path.to_owned());
        error.statement_id = self.statement.clone();
        error.warning = matches!(issue, Issue::NoRoot { reason: NoRootReason::Fallback });
        self.errors.push(error);
    }
}

/// The outcome of a check: the value as it was, a cleaned copy, or invalid (after reporting why).
pub enum Checked {
    Same,
    New(Value),
    Invalid,
}

impl Checked {
    /// The value after the check, or `None` when invalid.
    pub fn into_value(self, original: &Value) -> Option<Value> {
        match self {
            Checked::Same => Some(original.clone()),
            Checked::New(v) => Some(v),
            Checked::Invalid => None,
        }
    }
}

/// What an invalid value becomes: its schema default, left out (optional), or invalid (required).
pub enum Fallback {
    Default(Value),
    Omit,
    Invalid,
}

/// lang-core `resolveInvalidValue`.
pub fn resolve_invalid(required: bool, default: Option<&Json>) -> Fallback {
    match default {
        Some(d) => Fallback::Default(Value::from_json(d)),
        None if required => Fallback::Invalid,
        None => Fallback::Omit,
    }
}

/// A schema fragment's `default`.
pub fn schema_default(schema: Option<&Json>) -> Option<&Json> {
    schema?.as_object()?.get("default")
}

fn ref_name(s: &Map<String, Json>) -> Option<&str> {
    s.get("$ref")?.as_str().and_then(|r| r.rsplit('/').next())
}

fn is_composite(s: &Map<String, Json>) -> bool {
    ["$ref", "anyOf", "oneOf", "allOf"].iter().any(|k| s.contains_key(*k))
}

/// Scalar leaf info: the allowed literals, or the expected `typeof`.
enum Leaf<'a> {
    Enum(Vec<&'a Json>),
    Type(&'static str),
    None,
}

fn leaf(s: &Map<String, Json>) -> Leaf<'_> {
    if let Some(Json::Array(values)) = s.get("enum") {
        return Leaf::Enum(values.iter().collect());
    }
    if let Some(c) = s.get("const") {
        return Leaf::Enum(vec![c]);
    }
    match s.get("type").and_then(Json::as_str) {
        Some("string") => Leaf::Type("string"),
        Some("number" | "integer") => Leaf::Type("number"),
        Some("boolean") => Leaf::Type("boolean"),
        _ => Leaf::None,
    }
}

/// A param's type for signatures and hints (lang-core `getTypeFromSchema`).
pub fn schema_type(schema: Option<&Json>) -> Option<String> {
    let s = schema?.as_object()?;
    if let Some(name) = ref_name(s) {
        return Some(name.to_owned());
    }
    match leaf(s) {
        Leaf::Enum(values) => Some(values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("|")),
        Leaf::Type(t) => Some(t.to_owned()),
        Leaf::None => s.get("type").and_then(Json::as_str).map(str::to_owned),
    }
}

/// `Header(title*: string, variant: "a"|"b")` (lang-core `buildParamsSignature`).
pub fn params_signature(component: &str, params: &[ParamDef]) -> String {
    let rendered: Vec<String> = params
        .iter()
        .map(|p| {
            let marked = if p.required { format!("{}*", p.name) } else { p.name.clone() };
            match schema_type(p.schema.as_ref()) {
                Some(t) => format!("{marked}: {t}"),
                None => marked,
            }
        })
        .collect();
    format!("{component}({})", rendered.join(", "))
}

/// A value equal to one of the literals (SameValueZero).
fn json_matches(value: &Value, literal: &Json) -> bool {
    match (value, literal) {
        (Value::Str(a), Json::String(b)) => **a == **b,
        (Value::Num(a), Json::Number(b)) => b.as_f64() == Some(*a),
        (Value::Bool(a), Json::Bool(b)) => a == b,
        _ => false,
    }
}

/// `JSON.stringify(v)` of a scalar for messages.
fn shown(value: &Value) -> String {
    value.json_text().unwrap_or_else(|| "undefined".into())
}

fn check_leaf(value: &Value, s: &Map<String, Json>, component: &str, path: &str, cx: &mut Checks) -> bool {
    let info = leaf(s);
    let mismatch = match &info {
        Leaf::None => return false,
        Leaf::Enum(_) if cx.partial => return false,
        Leaf::Enum(values) => {
            if !matches!(value.type_of(), "string" | "number" | "boolean") || values.iter().any(|v| json_matches(value, v))
            {
                return false;
            }
            let expected = values.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
            (format!("one of [{expected}]"), shown(value))
        }
        Leaf::Type(t) => {
            if *t == value.type_of() {
                return false;
            }
            ((*t).to_owned(), value.js_type().to_owned())
        }
    };
    cx.push(component, path, Issue::TypeMismatch { expected: mismatch.0, actual: mismatch.1 });
    true
}

fn check_element_position(el: &Element, s: &Map<String, Json>, component: &str, path: &str, cx: &mut Checks) -> bool {
    if is_composite(s) {
        return false;
    }
    let ty = s.get("type").and_then(Json::as_str);
    if ty.is_some() || matches!(s.get("enum"), Some(Json::Array(_))) || s.contains_key("const") {
        cx.push(
            component,
            path,
            Issue::TypeMismatch {
                expected: ty.unwrap_or("a literal value").to_owned(),
                actual: format!("component \"{}\"", el.type_name),
            },
        );
        return true;
    }
    false
}

fn slot_ref_names(s: &Map<String, Json>) -> Vec<Option<&str>> {
    match s.get("anyOf").or_else(|| s.get("oneOf")) {
        Some(Json::Array(options)) => options.iter().map(|o| o.as_object().and_then(ref_name)).collect(),
        _ => vec![ref_name(s)],
    }
}

fn only_component_slot(s: &Map<String, Json>, cx: &Checks) -> bool {
    let names = slot_ref_names(s);
    !names.is_empty() && names.iter().all(|n| n.is_some_and(|n| cx.cat.is_some_and(|cat| cat.has_component(n))))
}

fn check_object(value: &Value, s: &Map<String, Json>, component: &str, path: &str, cx: &mut Checks) -> Checked {
    let obj = match value {
        Value::Obj(obj) => obj,
        Value::Arr(_) | Value::Str(_) | Value::Num(_) | Value::Bool(_) => {
            cx.push(
                component,
                path,
                Issue::TypeMismatch { expected: "object".into(), actual: value.js_type().into() },
            );
            return Checked::Invalid;
        }
        // Plans and bindings are objects too; their members are not data the schema describes.
        _ => return Checked::Same,
    };
    let empty = Map::new();
    let props = s.get("properties").and_then(Json::as_object).unwrap_or(&empty);
    let required: Vec<&str> =
        s.get("required").and_then(Json::as_array).map(|r| r.iter().filter_map(Json::as_str).collect()).unwrap_or_default();
    let mut out: Option<Obj> = None;
    let mut invalid = false;
    if !cx.partial {
        for key in &required {
            let current = obj.get(key);
            if current.is_none_or(Value::is_nullish) {
                if let Some(fallback) = schema_default(props.get(*key)) {
                    out.get_or_insert_with(|| (**obj).clone()).insert(*key, Value::from_json(fallback));
                    continue;
                }
                let issue = if current.is_some() {
                    Issue::NullRequired { signature: None }
                } else {
                    Issue::MissingRequired { signature: None }
                };
                cx.push(component, &format!("{path}/{key}"), issue);
                invalid = true;
            }
        }
    }
    for (key, sub) in props {
        let Some(current) = obj.get(key) else { continue };
        let next = match validate(current, Some(sub), component, &format!("{path}/{key}"), cx) {
            Checked::Same => continue,
            Checked::New(v) => Some(v),
            Checked::Invalid => match resolve_invalid(required.contains(&key.as_str()), schema_default(Some(sub))) {
                Fallback::Default(v) if v.same(current) => continue,
                Fallback::Default(v) => Some(v),
                Fallback::Omit => None,
                Fallback::Invalid => {
                    invalid = true;
                    continue;
                }
            },
        };
        let copy = out.get_or_insert_with(|| (**obj).clone());
        match next {
            Some(v) => copy.insert(key.clone(), v),
            None => {
                copy.remove(key);
            }
        }
    }
    if invalid {
        return Checked::Invalid;
    }
    out.map_or(Checked::Same, |o| Checked::New(Value::from(o)))
}

fn check_array(value: &Value, s: &Map<String, Json>, component: &str, path: &str, cx: &mut Checks) -> Checked {
    let Value::Arr(items) = value else {
        cx.push(component, path, Issue::TypeMismatch { expected: "array".into(), actual: value.js_type().into() });
        return Checked::Invalid;
    };
    let Some(item_schema) = s.get("items").filter(|i| i.is_object()) else { return Checked::Same };
    let mut out: Option<Vec<Value>> = None;
    for (i, item) in items.iter().enumerate() {
        match validate(item, Some(item_schema), component, &format!("{path}/{i}"), cx) {
            Checked::Same => {
                if let Some(out) = &mut out {
                    out.push(item.clone());
                }
            }
            Checked::New(v) => out.get_or_insert_with(|| items[..i].to_vec()).push(v),
            Checked::Invalid => {
                out.get_or_insert_with(|| items[..i].to_vec());
            }
        }
    }
    out.map_or(Checked::Same, |o| Checked::New(Value::from(o)))
}

/// Checks a materialized value against a JSON Schema fragment (lang-core `validateSchemaValue`): objects and arrays
/// recursively (an invalid array item is pruned; an invalid member takes its default, is left out when optional, or
/// makes the object invalid), leaves by type and enum, a component only by its position. Every violation is reported.
pub fn validate(value: &Value, schema: Option<&Json>, component: &str, path: &str, cx: &mut Checks) -> Checked {
    let Some(s) = schema.and_then(Json::as_object) else { return Checked::Same };
    if value.is_nullish() || matches!(value, Value::Ast(_)) {
        return Checked::Same;
    }
    if let Value::Element(el) = value {
        return if check_element_position(el, s, component, path, cx) { Checked::Invalid } else { Checked::Same };
    }
    if is_composite(s) {
        if !only_component_slot(s, cx) {
            return Checked::Same;
        }
        let actual = match value {
            Value::Arr(_) => "array".to_owned(),
            v if v.type_of() == "object" => "plain object".to_owned(),
            v => v.type_of().to_owned(),
        };
        let expected = slot_ref_names(s).into_iter().map(|n| n.unwrap_or("undefined")).collect::<Vec<_>>().join(" | ");
        cx.push(component, path, Issue::TypeMismatch { expected, actual });
        return Checked::Invalid;
    }
    match s.get("type").and_then(Json::as_str) {
        Some("object") => check_object(value, s, component, path, cx),
        Some("array") => check_array(value, s, component, path, cx),
        _ => {
            if check_leaf(value, s, component, path, cx) {
                Checked::Invalid
            } else {
                Checked::Same
            }
        }
    }
}
