//! Built-in functions and action steps, and the reserved calls (lang-core `parser/builtins.ts`).

use std::cmp::Ordering;

use super::value::{Obj, Value};

/// A call's kind in the registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallKind {
    Function,
    Action,
}

/// One param of a component, function or action.
#[derive(Clone, Debug, PartialEq)]
pub struct ParamDef {
    pub name: String,
    pub required: bool,
    /// The schema's `default` (`null` is a default too).
    pub default: Option<serde_json::Value>,
    /// The param's JSON Schema, with data `$ref`s inlined.
    pub schema: Option<serde_json::Value>,
}

impl ParamDef {
    fn named(name: &str, required: bool) -> ParamDef {
        ParamDef { name: name.to_owned(), required, default: None, schema: None }
    }
}

/// A function or action in the call registry (lang-core `CallDef`).
#[derive(Clone, Debug, PartialEq)]
pub struct CallDef {
    pub kind: CallKind,
    pub params: Vec<ParamDef>,
    /// Built-ins coerce their args: they are mapped by name, unchecked.
    pub builtin: bool,
    /// `@Each`, `Action`, `@Run`, `@Set`, `@Reset` get their args unevaluated.
    pub lazy: bool,
}

/// The built-in functions in prompt order: name, params, lazy.
const FUNCTIONS: &[(&str, &[&str], bool)] = &[
    ("Count", &["array"], false),
    ("First", &["array"], false),
    ("Last", &["array"], false),
    ("Sum", &["numbers"], false),
    ("Avg", &["numbers"], false),
    ("Min", &["numbers"], false),
    ("Max", &["numbers"], false),
    ("Sort", &["array", "field", "direction"], false),
    ("Filter", &["array", "field", "operator", "value"], false),
    ("Round", &["number", "decimals"], false),
    ("Abs", &["number"], false),
    ("Floor", &["number"], false),
    ("Ceil", &["number"], false),
    ("Each", &["array", "varName", "template"], true),
];

/// The built-in steps: name, params, lazy.
const STEPS: &[(&str, &[&str], bool)] = &[
    ("Run", &["ref"], true),
    ("ToAssistant", &["message", "context"], false),
    ("OpenUrl", &["url"], false),
    ("Set", &["variable", "value"], true),
    ("Reset", &["variable"], true),
];

/// The built-in functions, steps and `Action`: every library's call registry starts with these.
pub fn builtin_calls() -> Vec<(String, CallDef)> {
    let def = |kind, params: &[&str], lazy| CallDef {
        kind,
        params: params.iter().map(|p| ParamDef::named(p, false)).collect(),
        builtin: true,
        lazy,
    };
    let mut out: Vec<(String, CallDef)> = FUNCTIONS
        .iter()
        .map(|(name, params, lazy)| ((*name).to_owned(), def(CallKind::Function, params, *lazy)))
        .chain(STEPS.iter().map(|(name, params, lazy)| ((*name).to_owned(), def(CallKind::Action, params, *lazy))))
        .collect();
    out.push((
        "Action".into(),
        CallDef { kind: CallKind::Action, params: vec![ParamDef::named("steps", true)], builtin: true, lazy: true },
    ));
    out
}

/// A built-in function, step or `Action` (not a component).
pub fn is_builtin(name: &str) -> bool {
    name == "Action" || FUNCTIONS.iter().any(|f| f.0 == name) || STEPS.iter().any(|s| s.0 == name)
}

/// A built-in function (not a step).
pub fn is_builtin_function(name: &str) -> bool {
    FUNCTIONS.iter().any(|f| f.0 == name)
}

/// A built-in step or `Action`.
pub fn is_builtin_step(name: &str) -> bool {
    name == "Action" || STEPS.iter().any(|s| s.0 == name)
}

/// The params of a built-in, by name.
pub fn builtin_params(name: &str) -> Vec<ParamDef> {
    FUNCTIONS
        .iter()
        .chain(STEPS)
        .find(|f| f.0 == name)
        .map(|f| f.1.iter().map(|p| ParamDef::named(p, false)).collect())
        .unwrap_or_else(|| if name == "Action" { vec![ParamDef::named("steps", true)] } else { Vec::new() })
}

/// `Query` and `Mutation`: statement-level calls only.
pub fn is_reserved_call(name: &str) -> bool {
    name == "Query" || name == "Mutation"
}

/// Runs an eager built-in function on its evaluated args.
pub fn call_builtin(name: &str, args: &Obj) -> Value {
    let arg = |key: &str| args.get(key).cloned().unwrap_or_default();
    match name {
        "Count" => match arg("array") {
            Value::Arr(items) => Value::Num(items.len() as f64),
            _ => Value::Num(0.0),
        },
        "First" => match arg("array") {
            Value::Arr(items) => items.first().cloned().filter(|v| !v.is_nullish()).unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "Last" => match arg("array") {
            Value::Arr(items) => items.last().cloned().filter(|v| !v.is_nullish()).unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "Sum" => match arg("numbers") {
            Value::Arr(items) => Value::Num(sum(&items)),
            _ => Value::Num(0.0),
        },
        "Avg" => match arg("numbers") {
            Value::Arr(items) if !items.is_empty() => Value::Num(sum(&items) / items.len() as f64),
            _ => Value::Num(0.0),
        },
        "Min" | "Max" => match arg("numbers") {
            Value::Arr(items) if !items.is_empty() => {
                let pick = |a: f64, b: f64| {
                    if a.is_nan() || b.is_nan() {
                        f64::NAN
                    } else if name == "Min" {
                        a.min(b)
                    } else {
                        a.max(b)
                    }
                };
                Value::Num(items.iter().fold(items[0].to_number(), |acc, b| pick(acc, b.to_number())))
            }
            _ => Value::Num(0.0),
        },
        "Sort" => sort(&arg("array"), &arg("field"), &arg("direction")),
        "Filter" => filter(&arg("array"), &arg("field"), &arg("operator"), &arg("value")),
        "Round" => {
            let decimals = arg("decimals");
            let d = if decimals.is_nullish() { 0.0 } else { decimals.to_number() };
            let factor = 10f64.powf(d);
            elementwise(&arg("number"), &|n| js_round(n * factor) / factor)
        }
        "Abs" => elementwise(&arg("number"), &f64::abs),
        "Floor" => elementwise(&arg("number"), &f64::floor),
        "Ceil" => elementwise(&arg("number"), &f64::ceil),
        _ => Value::Null,
    }
}

fn sum(items: &[Value]) -> f64 {
    items.iter().fold(0.0, |acc, v| acc + v.to_number())
}

fn elementwise(value: &Value, f: &dyn Fn(f64) -> f64) -> Value {
    match value {
        Value::Arr(items) => Value::from(items.iter().map(|item| elementwise(item, f)).collect::<Vec<_>>()),
        other => Value::Num(f(other.to_number())),
    }
}

/// `Math.round`: halves round up.
fn js_round(n: f64) -> f64 {
    if !n.is_finite() {
        return n;
    }
    let floor = n.floor();
    if n - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `resolveField`: `obj[path]`, or a dot path.
fn resolve_field(obj: &Value, path: &str) -> Value {
    if path.is_empty() || obj.is_nullish() {
        return Value::Undefined;
    }
    let mut cur = obj.clone();
    for part in path.split('.') {
        if cur.is_nullish() {
            return Value::Undefined;
        }
        cur = cur.get(part);
    }
    cur
}

fn is_numeric(v: &Value) -> bool {
    match v {
        Value::Num(_) => true,
        Value::Str(s) => !s.is_empty() && !v.js_number().is_nan(),
        _ => false,
    }
}

fn sort(array: &Value, field: &Value, direction: &Value) -> Value {
    let Value::Arr(items) = array else { return array.clone() };
    let field = if field.is_nullish() { String::new() } else { field.js_string() };
    let desc = (if direction.is_nullish() { "asc".to_owned() } else { direction.js_string() }) == "desc";
    let compare = |a: &Value, b: &Value| -> f64 {
        let (av, bv) =
            if field.is_empty() { (a.clone(), b.clone()) } else { (resolve_field(a, &field), resolve_field(b, &field)) };
        if is_numeric(&av) && is_numeric(&bv) {
            let diff = av.to_number() - bv.to_number();
            return if desc { -diff } else { diff };
        }
        let text = |v: &Value| if v.is_nullish() { String::new() } else { v.js_string() };
        let cmp = match locale_compare(&text(&av), &text(&bv)) {
            Ordering::Less => -1.0,
            Ordering::Equal => 0.0,
            Ordering::Greater => 1.0,
        };
        if desc { -cmp } else { cmp }
    };
    Value::from(js_sort(items.as_ref().clone(), &compare))
}

fn filter(array: &Value, field: &Value, operator: &Value, value: &Value) -> Value {
    let Value::Arr(items) = array else { return Value::from(Vec::new()) };
    let field = if field.is_nullish() { String::new() } else { field.js_string() };
    let op = if operator.is_nullish() { "==".to_owned() } else { operator.js_string() };
    let kept = items
        .iter()
        .filter(|item| {
            let v = if field.is_empty() { (*item).clone() } else { resolve_field(item, &field) };
            match op.as_str() {
                "==" => v.loose_eq(value),
                "!=" => !v.loose_eq(value),
                ">" => v.to_number() > value.to_number(),
                "<" => v.to_number() < value.to_number(),
                ">=" => v.to_number() >= value.to_number(),
                "<=" => v.to_number() <= value.to_number(),
                "contains" => {
                    let text = |x: &Value| if x.is_nullish() { String::new() } else { x.js_string() };
                    text(&v).contains(&text(value))
                }
                _ => false,
            }
        })
        .cloned()
        .collect::<Vec<_>>();
    Value::from(kept)
}

/// `Array.prototype.sort` as V8 runs it: `undefined` last, then an array shorter than 64 as one run extended by
/// binary insertion, a longer one by a stable merge sort. A comparator result of NaN counts as 0.
pub fn js_sort(items: Vec<Value>, compare: &dyn Fn(&Value, &Value) -> f64) -> Vec<Value> {
    let total = items.len();
    let mut a: Vec<Value> = items.into_iter().filter(|v| !matches!(v, Value::Undefined)).collect();
    let undefined = total - a.len();
    let less = |x: &Value, y: &Value| compare(x, y) < 0.0;
    if a.len() >= 2 {
        if a.len() < 64 {
            // One natural run, then binary insertion of the rest.
            let mut run = 2;
            let descending = less(&a[1], &a[0]);
            while run < a.len() {
                let order = compare(&a[run], &a[run - 1]);
                if (descending && order >= 0.0) || (!descending && order < 0.0) {
                    break;
                }
                run += 1;
            }
            if descending {
                a[..run].reverse();
            }
            for start in run..a.len() {
                let pivot = a[start].clone();
                let (mut left, mut right) = (0, start);
                while left < right {
                    let mid = left + (right - left) / 2;
                    if less(&pivot, &a[mid]) {
                        right = mid;
                    } else {
                        left = mid + 1;
                    }
                }
                a[left..=start].rotate_right(1);
            }
        } else {
            let mut width = 1;
            while width < a.len() {
                let mut lo = 0;
                while lo < a.len() - width {
                    let mid = lo + width;
                    let hi = (lo + 2 * width).min(a.len());
                    let (mut i, mut j) = (lo, mid);
                    let mut merged = Vec::with_capacity(hi - lo);
                    while i < mid && j < hi {
                        if less(&a[j], &a[i]) {
                            merged.push(a[j].clone());
                            j += 1;
                        } else {
                            merged.push(a[i].clone());
                            i += 1;
                        }
                    }
                    merged.extend_from_slice(&a[i..mid]);
                    merged.extend_from_slice(&a[j..hi]);
                    a.splice(lo..hi, merged);
                    lo += 2 * width;
                }
                width *= 2;
            }
        }
    }
    a.extend(std::iter::repeat_n(Value::Undefined, undefined));
    a
}

/// `String.prototype.localeCompare` approximated for the root collation (ICU's default for English): spaces, then
/// punctuation and symbols, then digits, then letters by base letter; accents break ties, then case (lower first).
/// Other scripts sort after Latin by code point.
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let keys = |s: &str| s.chars().map(collation_key).collect::<Vec<_>>();
    let (ka, kb) = (keys(a), keys(b));
    let level = |n: usize| {
        let pa = ka.iter().map(|k| k[n]).filter(|w| *w != 0);
        let pb = kb.iter().map(|k| k[n]).filter(|w| *w != 0);
        pa.cmp(pb)
    };
    level(0).then_with(|| level(1)).then_with(|| level(2)).then_with(|| a.cmp(b))
}

/// Primary, secondary and tertiary weights of one character.
fn collation_key(c: char) -> [u32; 3] {
    let (base, accent) = fold_accent(c);
    let lower = base.to_lowercase().next().unwrap_or(base);
    let case = u32::from(base.is_uppercase()) + 1;
    let primary = if base.is_whitespace() {
        0x100 + base as u32
    } else if base.is_ascii_digit() {
        0x30_000 + base as u32
    } else if lower.is_alphabetic() {
        if lower.is_ascii() { 0x40_000 + lower as u32 } else { 0x50_000 + lower as u32 }
    } else {
        0x10_000 + base as u32
    };
    [primary, accent + 1, case]
}

/// A Latin letter with a diacritic as its base letter and an accent id (0 for none).
fn fold_accent(c: char) -> (char, u32) {
    const TABLE: &[(&str, char)] = &[
        ("ÀÁÂÃÄÅĀĂĄ", 'A'),
        ("àáâãäåāăą", 'a'),
        ("ÇĆĈĊČ", 'C'),
        ("çćĉċč", 'c'),
        ("ĎĐ", 'D'),
        ("ďđ", 'd'),
        ("ÈÉÊËĒĔĖĘĚ", 'E'),
        ("èéêëēĕėęě", 'e'),
        ("ĜĞĠĢ", 'G'),
        ("ĝğġģ", 'g'),
        ("ĤĦ", 'H'),
        ("ĥħ", 'h'),
        ("ÌÍÎÏĨĪĬĮİ", 'I'),
        ("ìíîïĩīĭįı", 'i'),
        ("Ĵ", 'J'),
        ("ĵ", 'j'),
        ("Ķ", 'K'),
        ("ķ", 'k'),
        ("ĹĻĽĿŁ", 'L'),
        ("ĺļľŀł", 'l'),
        ("ÑŃŅŇ", 'N'),
        ("ñńņň", 'n'),
        ("ÒÓÔÕÖØŌŎŐ", 'O'),
        ("òóôõöøōŏő", 'o'),
        ("ŔŖŘ", 'R'),
        ("ŕŗř", 'r'),
        ("ŚŜŞŠ", 'S'),
        ("śŝşš", 's'),
        ("ŢŤŦ", 'T'),
        ("ţťŧ", 't'),
        ("ÙÚÛÜŨŪŬŮŰŲ", 'U'),
        ("ùúûüũūŭůűų", 'u'),
        ("Ŵ", 'W'),
        ("ŵ", 'w'),
        ("ÝŸŶ", 'Y'),
        ("ýÿŷ", 'y'),
        ("ŹŻŽ", 'Z'),
        ("źżž", 'z'),
    ];
    if c.is_ascii() {
        return (c, 0);
    }
    for (variants, base) in TABLE {
        if let Some(i) = variants.chars().position(|v| v == c) {
            return (*base, i as u32 + 1);
        }
    }
    (c, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_compare_sorts_like_the_root_collation() {
        let mut words = vec!["b", "B", "a", "é", "Z"];
        words.sort_by(|a, b| locale_compare(a, b));
        assert_eq!(words, ["a", "b", "B", "é", "Z"]);
    }

    #[test]
    fn round_rounds_halves_up() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
    }
}
