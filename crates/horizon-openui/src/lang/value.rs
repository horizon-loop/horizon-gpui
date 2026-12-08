//! The values a program evaluates to, with JavaScript's semantics where lang-core relies on them: `undefined` beside
//! `null`, `typeof`, truthiness, `String(v)`, `Number(v)`, loose `==` and `Object.is`. Arrays, objects and elements are
//! reference-counted and compared by identity where JavaScript compares references.

use std::fmt::Write as _;
use std::rc::Rc;

use serde_json::Value as Json;

use super::ast::{Ast, RefType};

/// An object: string keys in insertion order (lang-core's objects come from program text and JSON, never with
/// integer-like keys that JavaScript would reorder).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj(Vec<(String, Value)>);

impl Obj {
    pub fn new() -> Self {
        Obj(Vec::new())
    }

    pub fn with_capacity(n: usize) -> Self {
        Obj(Vec::with_capacity(n))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    /// Sets `key`, keeping its position when it exists (JavaScript property assignment).
    pub fn insert(&mut self, key: impl Into<String>, value: Value) {
        let key = key.into();
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, slot)) => *slot = value,
            None => self.0.push((key, value)),
        }
    }

    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let index = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(index).1)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.0.iter().map(|(k, v)| (k, v))
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.0.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.0.iter().map(|(_, v)| v)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut Value> {
        self.0.iter_mut().map(|(_, v)| v)
    }

    pub fn to_json(&self) -> Json {
        Json::Object(
            self.0
                .iter()
                .filter(|(_, v)| !matches!(v, Value::Undefined))
                .map(|(k, v)| (k.clone(), v.to_json()))
                .collect(),
        )
    }
}

impl FromIterator<(String, Value)> for Obj {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(iter: I) -> Self {
        let mut obj = Obj::new();
        for (k, v) in iter {
            obj.insert(k, v);
        }
        obj
    }
}

impl IntoIterator for Obj {
    type Item = (String, Value);
    type IntoIter = std::vec::IntoIter<(String, Value)>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// A component the parser resolved (lang-core `ElementNode`).
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// The component name in the library.
    pub type_name: String,
    /// Named props, in the library's positional order.
    pub props: Obj,
    /// The statement it came from (`header` of `header = Text(...)`); none for an inline component.
    pub statement_id: Option<String>,
    /// The call's id: its statement's name, or `name.n` for the nth call inside statement `name`.
    pub component_id: Option<String>,
    /// The parser had not received all of it yet.
    pub partial: bool,
    /// False when every prop is a literal: evaluation skips it.
    pub has_dynamic_props: Option<bool>,
}

/// `$name = expr` with `$value` the user's input: a two-way prop bound to a `$variable` (lang-core `ReactiveAssign`).
#[derive(Clone, Debug, PartialEq)]
pub struct Assign {
    pub target: String,
    pub expr: Rc<Ast>,
}

/// One step of an action plan (lang-core `ActionStep`).
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// `@Run(query or mutation)`.
    Run { statement_id: String, ref_type: RefType },
    /// `@ToAssistant(message, context?)`.
    ToAssistant { message: String, context: Option<Value> },
    /// `@OpenUrl(url)`.
    OpenUrl { url: String },
    /// `@Set($name, value)`: the value is evaluated when the step runs.
    Set { target: String, value: Rc<Ast> },
    /// `@Reset($a, $b)`.
    Reset { targets: Vec<String> },
    /// A library action made by a real call.
    Custom { name: String, params: Obj },
    /// A step object read from data (`Action([{type: "open_url", url}])`): it runs by its `type`, as lang-core's.
    Data(Value),
}

/// An evaluated action (lang-core `ActionPlan`): the steps a press runs in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub steps: Vec<Step>,
}

/// A program value. `Ast` is a runtime expression the parser kept for the evaluator.
#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Rc<str>),
    Arr(Rc<Vec<Value>>),
    Obj(Rc<Obj>),
    Element(Rc<Element>),
    Ast(Rc<Ast>),
    Assign(Rc<Assign>),
    Plan(Rc<Plan>),
}

/// Structural equality (key order counts); `NaN` equals `NaN`. JavaScript identity is [`Value::same`].
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Arr(a), Value::Arr(b)) => a == b,
            (Value::Obj(a), Value::Obj(b)) => a == b,
            (Value::Element(a), Value::Element(b)) => a == b,
            (Value::Ast(a), Value::Ast(b)) => a == b,
            (Value::Assign(a), Value::Assign(b)) => a == b,
            (Value::Plan(a), Value::Plan(b)) => a == b,
            _ => false,
        }
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Str(s.into())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Str(s.into())
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Value::Num(n)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}

impl From<Obj> for Value {
    fn from(o: Obj) -> Self {
        Value::Obj(Rc::new(o))
    }
}

impl From<Vec<Value>> for Value {
    fn from(items: Vec<Value>) -> Self {
        Value::Arr(Rc::new(items))
    }
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(s.into())
    }

    /// `null` or `undefined` (JavaScript `v == null`).
    pub fn is_nullish(&self) -> bool {
        matches!(self, Value::Null | Value::Undefined)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_obj(&self) -> Option<&Obj> {
        match self {
            Value::Obj(obj) => Some(obj),
            _ => None,
        }
    }

    pub fn as_element(&self) -> Option<&Rc<Element>> {
        match self {
            Value::Element(el) => Some(el),
            _ => None,
        }
    }

    /// An object a JavaScript runtime sees as one: plain objects, elements, ASTs, bindings and plans.
    pub fn is_object_like(&self) -> bool {
        matches!(self, Value::Obj(_) | Value::Element(_) | Value::Ast(_) | Value::Assign(_) | Value::Plan(_))
    }

    /// `typeof v`, with lang-core's `jsType`: arrays are `"array"`.
    pub fn js_type(&self) -> &'static str {
        match self {
            Value::Undefined => "undefined",
            Value::Bool(_) => "boolean",
            Value::Num(_) => "number",
            Value::Str(_) => "string",
            Value::Arr(_) => "array",
            _ => "object",
        }
    }

    /// `typeof v`.
    pub fn type_of(&self) -> &'static str {
        match self {
            Value::Arr(_) => "object",
            other => other.js_type(),
        }
    }

    /// JavaScript truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Undefined | Value::Null => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Str(s) => !s.is_empty(),
            _ => true,
        }
    }

    /// lang-core's `toNumber` (builtins.ts): numbers as they are, numeric strings (else 0), booleans 1/0, else 0.
    pub fn to_number(&self) -> f64 {
        match self {
            Value::Num(n) => *n,
            Value::Str(s) => {
                let n = js_string_to_number(s);
                if n.is_nan() { 0.0 } else { n }
            }
            Value::Bool(b) => f64::from(u8::from(*b)),
            _ => 0.0,
        }
    }

    /// JavaScript `Number(v)`.
    pub fn js_number(&self) -> f64 {
        match self {
            Value::Undefined => f64::NAN,
            Value::Null => 0.0,
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::Num(n) => *n,
            Value::Str(s) => js_string_to_number(s),
            Value::Arr(_) => js_string_to_number(&self.js_string()),
            _ => f64::NAN,
        }
    }

    /// JavaScript `String(v)`.
    pub fn js_string(&self) -> String {
        match self {
            Value::Undefined => "undefined".into(),
            Value::Null => "null".into(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => js_number_string(*n),
            Value::Str(s) => s.to_string(),
            Value::Arr(items) => {
                let mut out = String::new();
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    if !item.is_nullish() {
                        out.push_str(&item.js_string());
                    }
                }
                out
            }
            _ => "[object Object]".into(),
        }
    }

    /// `Object.is`: primitives by value (`NaN` is `NaN`, `0` is not `-0`), the rest by reference.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => {
                (a.is_nan() && b.is_nan()) || (a == b && a.is_sign_negative() == b.is_sign_negative())
            }
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::Arr(a), Value::Arr(b)) => Rc::ptr_eq(a, b),
            (Value::Obj(a), Value::Obj(b)) => Rc::ptr_eq(a, b),
            (Value::Element(a), Value::Element(b)) => Rc::ptr_eq(a, b),
            (Value::Ast(a), Value::Ast(b)) => Rc::ptr_eq(a, b),
            (Value::Assign(a), Value::Assign(b)) => Rc::ptr_eq(a, b),
            (Value::Plan(a), Value::Plan(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// JavaScript `===` (as `Object.is`, but `NaN !== NaN` and `0 === -0`).
    pub fn strict_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Num(a), Value::Num(b)) => a == b,
            _ => self.same(other),
        }
    }

    /// JavaScript loose equality `==`.
    pub fn loose_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (a, b) if a.is_nullish() || b.is_nullish() => a.is_nullish() && b.is_nullish(),
            (Value::Num(_), Value::Num(_))
            | (Value::Str(_), Value::Str(_))
            | (Value::Bool(_), Value::Bool(_)) => self.strict_eq(other),
            (a, b) if !a.is_primitive() && !b.is_primitive() => a.same(b),
            (Value::Bool(_), _) => Value::Num(self.js_number()).loose_eq(other),
            (_, Value::Bool(_)) => self.loose_eq(&Value::Num(other.js_number())),
            (Value::Num(a), Value::Str(_)) => *a == other.js_number(),
            (Value::Str(_), Value::Num(b)) => self.js_number() == *b,
            // An object against a primitive compares its primitive form (`[5] == 5`, `{} == "[object Object]"`).
            (a, b) if !a.is_primitive() => Value::from(a.js_string()).loose_eq(b),
            (a, b) => a.loose_eq(&Value::from(b.js_string())),
        }
    }

    fn is_primitive(&self) -> bool {
        matches!(self, Value::Undefined | Value::Null | Value::Bool(_) | Value::Num(_) | Value::Str(_))
    }

    /// `obj[key]` for a property name: object members, array and string indexes and `length`, element fields.
    pub fn get(&self, key: &str) -> Value {
        match self {
            Value::Obj(obj) => obj.get(key).cloned().unwrap_or_default(),
            Value::Arr(items) => {
                if key == "length" {
                    return Value::Num(items.len() as f64);
                }
                array_index(key).and_then(|i| items.get(i)).cloned().unwrap_or_default()
            }
            Value::Str(s) => {
                let units: Vec<u16> = s.encode_utf16().collect();
                if key == "length" {
                    return Value::Num(units.len() as f64);
                }
                array_index(key)
                    .and_then(|i| units.get(i))
                    .map(|unit| Value::from(String::from_utf16_lossy(&[*unit])))
                    .unwrap_or_default()
            }
            Value::Element(el) => match key {
                "type" => Value::str("element"),
                "typeName" => Value::str(&el.type_name),
                "props" => Value::from(el.props.clone()),
                "partial" => Value::Bool(el.partial),
                "statementId" => el.statement_id.as_deref().map(Value::str).unwrap_or_default(),
                "componentId" => el.component_id.as_deref().map(Value::str).unwrap_or_default(),
                _ => Value::Undefined,
            },
            Value::Plan(plan) if key == "steps" => {
                Value::from(plan.steps.iter().map(Step::to_value).collect::<Vec<_>>())
            }
            Value::Assign(assign) => match key {
                "__reactive" => Value::str("assign"),
                "target" => Value::str(&assign.target),
                _ => Value::Undefined,
            },
            _ => Value::Undefined,
        }
    }

    /// `"key" in obj` for objects and the object forms of elements and plans.
    pub fn has(&self, key: &str) -> bool {
        match self {
            Value::Obj(obj) => obj.contains_key(key),
            Value::Plan(_) => key == "steps",
            Value::Element(_) => matches!(key, "type" | "typeName" | "props" | "partial"),
            Value::Assign(_) => matches!(key, "__reactive" | "target" | "expr"),
            _ => false,
        }
    }

    /// A plan, or a data object with a `steps` list (lang-core `isActionPlan`).
    pub fn is_plan_like(&self) -> bool {
        match self {
            Value::Plan(_) => true,
            Value::Obj(obj) => matches!(obj.get("steps"), Some(Value::Arr(_))),
            _ => false,
        }
    }

    /// `JSON.parse(JSON.stringify(v))` as JSON: `undefined` members are left out and `undefined` items are `null`,
    /// non-finite numbers are `null`, whole numbers have no fraction.
    pub fn to_json(&self) -> Json {
        match self {
            Value::Undefined | Value::Null => Json::Null,
            Value::Bool(b) => Json::Bool(*b),
            Value::Num(n) => json_number(*n),
            Value::Str(s) => Json::String(s.to_string()),
            Value::Arr(items) => Json::Array(items.iter().map(Value::to_json).collect()),
            Value::Obj(obj) => obj.to_json(),
            Value::Element(el) => {
                let mut out = serde_json::Map::new();
                out.insert("type".into(), "element".into());
                if let Some(id) = &el.statement_id {
                    out.insert("statementId".into(), id.clone().into());
                }
                if let Some(id) = &el.component_id {
                    out.insert("componentId".into(), id.clone().into());
                }
                out.insert("typeName".into(), el.type_name.clone().into());
                out.insert("props".into(), el.props.to_json());
                out.insert("partial".into(), el.partial.into());
                if let Some(dynamic) = el.has_dynamic_props {
                    out.insert("hasDynamicProps".into(), dynamic.into());
                }
                Json::Object(out)
            }
            Value::Ast(ast) => ast.to_json(),
            Value::Assign(assign) => {
                serde_json::json!({ "__reactive": "assign", "target": assign.target, "expr": assign.expr.to_json() })
            }
            Value::Plan(plan) => {
                serde_json::json!({ "steps": plan.steps.iter().map(|s| s.to_value().to_json()).collect::<Vec<_>>() })
            }
        }
    }

    /// A JSON value as program data.
    pub fn from_json(json: &Json) -> Value {
        match json {
            Json::Null => Value::Null,
            Json::Bool(b) => Value::Bool(*b),
            Json::Number(n) => Value::Num(n.as_f64().unwrap_or(f64::NAN)),
            Json::String(s) => Value::from(s.as_str()),
            Json::Array(items) => Value::from(items.iter().map(Value::from_json).collect::<Vec<_>>()),
            Json::Object(map) => Value::from(map.iter().map(|(k, v)| (k.clone(), Value::from_json(v))).collect::<Obj>()),
        }
    }

    /// `JSON.stringify(v)`, compact; `None` for `undefined`.
    pub fn json_text(&self) -> Option<String> {
        (!matches!(self, Value::Undefined)).then(|| self.to_json().to_string())
    }
}

impl Step {
    /// The step as lang-core's step object (`{type: "open_url", url}`).
    pub fn to_value(&self) -> Value {
        let mut o = Obj::new();
        match self {
            Step::Run { statement_id, ref_type } => {
                o.insert("type", Value::str("run"));
                o.insert("statementId", Value::str(statement_id));
                o.insert("refType", Value::str(ref_type.as_str()));
            }
            Step::ToAssistant { message, context } => {
                o.insert("type", Value::str("continue_conversation"));
                o.insert("message", Value::str(message));
                if let Some(context) = context {
                    o.insert("context", context.clone());
                }
            }
            Step::OpenUrl { url } => {
                o.insert("type", Value::str("open_url"));
                o.insert("url", Value::str(url));
            }
            Step::Set { target, value } => {
                o.insert("type", Value::str("set"));
                o.insert("target", Value::str(target));
                o.insert("valueAST", Value::Ast(value.clone()));
            }
            Step::Reset { targets } => {
                o.insert("type", Value::str("reset"));
                o.insert("targets", Value::from(targets.iter().map(|t| Value::str(t)).collect::<Vec<_>>()));
            }
            Step::Custom { name, params } => {
                o.insert("type", Value::str("custom_action"));
                o.insert("name", Value::str(name));
                o.insert("params", Value::from(params.clone()));
            }
            Step::Data(value) => return value.clone(),
        }
        Value::from(o)
    }

    /// The step's `type` (`step.type`).
    pub fn kind(&self) -> Option<String> {
        match self {
            Step::Run { .. } => Some("run".into()),
            Step::ToAssistant { .. } => Some("continue_conversation".into()),
            Step::OpenUrl { .. } => Some("open_url".into()),
            Step::Set { .. } => Some("set".into()),
            Step::Reset { .. } => Some("reset".into()),
            Step::Custom { .. } => Some("custom_action".into()),
            Step::Data(value) => match value.get("type") {
                Value::Str(s) => Some(s.to_string()),
                Value::Undefined => None,
                other => Some(other.js_string()),
            },
        }
    }
}

fn array_index(key: &str) -> Option<usize> {
    if key.is_empty() || (key.len() > 1 && key.starts_with('0')) || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    key.parse().ok()
}

/// A JSON number: whole numbers in `i64` range without a fraction, non-finite ones as `null`.
pub fn json_number(n: f64) -> Json {
    if !n.is_finite() {
        return Json::Null;
    }
    if n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15 {
        return Json::from(n as i64);
    }
    serde_json::Number::from_f64(n).map_or(Json::Null, Json::Number)
}

/// JavaScript `Number(text)`: trimmed, empty is 0, decimal, `0x`/`0o`/`0b` integers, `Infinity`; anything else NaN.
pub fn js_string_to_number(text: &str) -> f64 {
    let t = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if t.is_empty() {
        return 0.0;
    }
    let radix = |digits: &str, radix: u32| -> f64 {
        if digits.is_empty() {
            return f64::NAN;
        }
        let mut n = 0f64;
        for c in digits.chars() {
            match c.to_digit(radix) {
                Some(d) => n = n * f64::from(radix) + f64::from(d),
                None => return f64::NAN,
            }
        }
        n
    };
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("0x") {
        return radix(rest, 16);
    }
    if let Some(rest) = lower.strip_prefix("0o") {
        return radix(rest, 8);
    }
    if let Some(rest) = lower.strip_prefix("0b") {
        return radix(rest, 2);
    }
    let (sign, body) = match t.as_bytes()[0] {
        b'-' => (-1.0, &t[1..]),
        b'+' => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    // A JavaScript StrDecimalLiteral: digits, an optional fraction, an optional exponent; at least one digit.
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return f64::NAN;
        }
    }
    if i != bytes.len() {
        return f64::NAN;
    }
    let normalized = if body.starts_with('.') { format!("0{body}") } else { body.to_owned() };
    let normalized = normalized.replace(".e", ".0e").replace(".E", ".0E");
    let normalized = if normalized.ends_with('.') { format!("{normalized}0") } else { normalized };
    normalized.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

/// JavaScript `Number.prototype.toString()` (ECMAScript Number::toString with the shortest round-trip digits).
pub fn js_number_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n == 0.0 {
        return "0".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let mut out = String::new();
    if n < 0.0 {
        out.push('-');
    }
    // `{:e}` prints the shortest digits that round-trip: "1.2345e6".
    let sci = format!("{:e}", n.abs());
    let (mantissa, exponent) = sci.split_once('e').expect("exponent");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let e: i32 = exponent.parse().expect("exponent digits");
    let point = e + 1; // ECMAScript's n: the decimal point's position after the first digit
    if k <= point && point <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (point - k) as usize));
    } else if 0 < point && point <= 21 {
        out.push_str(&digits[..point as usize]);
        out.push('.');
        out.push_str(&digits[point as usize..]);
    } else if -6 < point && point <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-point) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        let _ = write!(out, "e{}{}", if point > 0 { "+" } else { "-" }, (point - 1).abs());
    }
    out
}

/// `JSON.stringify(text)`: a JSON string literal.
pub fn json_string(text: &str) -> String {
    Json::String(text.to_owned()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_javascript() {
        for (n, s) in [
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (1.5e-7, "1.5e-7"),
            (0.000001, "0.000001"),
            (123456.789, "123456.789"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(js_number_string(n), s);
        }
    }

    #[test]
    fn strings_convert_as_javascript() {
        assert_eq!(js_string_to_number(" 12 "), 12.0);
        assert_eq!(js_string_to_number(""), 0.0);
        assert_eq!(js_string_to_number("0x1f"), 31.0);
        assert_eq!(js_string_to_number(".5"), 0.5);
        assert_eq!(js_string_to_number("5."), 5.0);
        assert!(js_string_to_number("12abc").is_nan());
        assert!(js_string_to_number("1e").is_nan());
        assert_eq!(js_string_to_number("-Infinity"), f64::NEG_INFINITY);
    }

    #[test]
    fn loose_equality_follows_javascript() {
        assert!(Value::Num(5.0).loose_eq(&Value::str("5")));
        assert!(Value::Null.loose_eq(&Value::Undefined));
        assert!(!Value::Null.loose_eq(&Value::Num(0.0)));
        assert!(Value::Bool(true).loose_eq(&Value::Num(1.0)));
        assert!(Value::from(vec![Value::Num(5.0)]).loose_eq(&Value::Num(5.0)));
        assert!(!Value::Num(f64::NAN).loose_eq(&Value::Num(f64::NAN)));
    }
}
