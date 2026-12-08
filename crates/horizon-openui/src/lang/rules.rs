//! Validation rules of inputs (lang-core `utils/validation.ts`; spec 1.0, section 5.4).

use horizon_a2ui::regex_subset::Regex;

use super::value::{Value, js_number_string};

/// One rule: `required`, `minLength: 3`, `pattern: "^[a-z]"`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub kind: String,
    pub arg: Option<Value>,
}

/// `{required: true, minLength: 5}` as rules, in key order; `false` and null entries are skipped.
pub fn parse_structured_rules(rules: &Value) -> Vec<Rule> {
    let Value::Obj(obj) = rules else { return Vec::new() };
    obj.iter()
        .filter(|(_, v)| !matches!(v, Value::Bool(false) | Value::Null | Value::Undefined))
        .map(|(k, v)| Rule { kind: k.clone(), arg: (!matches!(v, Value::Bool(true))).then(|| v.clone()) })
        .collect()
}

/// Whether `rules` holds any rule.
pub fn has_rules(rules: &Value) -> bool {
    !parse_structured_rules(rules).is_empty()
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Undefined | Value::Null => true,
        Value::Str(s) => s.is_empty(),
        Value::Arr(items) => items.is_empty(),
        Value::Obj(obj) => match obj.get("value") {
            // A form field `{value, componentType}`: its value.
            Some(v) => is_empty(v),
            None => obj.is_empty(),
        },
        _ => false,
    }
}

fn number_arg(arg: &Option<Value>) -> f64 {
    arg.as_ref().map_or(f64::NAN, Value::js_number)
}

/// `parseFloat`: the longest decimal prefix (`"12abc"` is 12), `Infinity`, or NaN.
fn parse_float(text: &str) -> f64 {
    let t = text.trim_start();
    let (sign, body) = match t.as_bytes().first() {
        Some(b'-') => (-1.0, &t[1..]),
        Some(b'+') => (1.0, &t[1..]),
        _ => (1.0, t),
    };
    if body.starts_with("Infinity") {
        return sign * f64::INFINITY;
    }
    let bytes = body.as_bytes();
    let digits = |mut i: usize| {
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut end = digits(0);
    let mut seen = end > 0;
    if end < bytes.len() && bytes[end] == b'.' {
        let after = digits(end + 1);
        seen |= after > end + 1;
        end = after;
    }
    if !seen {
        return f64::NAN;
    }
    if end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
        let mut i = end + 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let after = digits(i);
        if after > i {
            end = after;
        }
    }
    let text = body[..end].trim_end_matches('.');
    let text = if text.starts_with('.') { format!("0{text}") } else { text.to_owned() };
    text.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// WHATWG `new URL(text)` succeeding, approximated: a scheme, and for the special schemes a host.
pub fn is_url(text: &str) -> bool {
    let t = text.trim_matches(|c: char| c <= ' ');
    let Some(colon) = t.find(':') else { return false };
    let scheme = &t[..colon];
    if scheme.is_empty()
        || !scheme.as_bytes()[0].is_ascii_alphabetic()
        || !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return false;
    }
    let rest = &t[colon + 1..];
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" | "ws" | "wss" | "ftp" => {
            let host = rest.trim_start_matches(['/', '\\']);
            let host = host.split(['/', '\\', '?', '#']).next().unwrap_or("");
            let host = host.rsplit('@').next().unwrap_or("");
            let host = host.rsplit_once(':').map_or(host, |(h, port)| {
                if port.bytes().all(|b| b.is_ascii_digit()) { h } else { host }
            });
            !host.is_empty() && !host.contains([' ', '<', '>', '^', '|', '%']) && !host.contains(char::is_whitespace)
        }
        _ => true,
    }
}

/// The first failing rule's message, or `None` when `value` passes every rule (lang-core `validate`).
pub fn validate(value: &Value, rules: &[Rule]) -> Option<String> {
    for rule in rules {
        let error = match rule.kind.as_str() {
            "required" => {
                if is_empty(value) {
                    Some("This field is required".to_owned())
                } else if let Value::Obj(obj) = value {
                    let all_bool = !obj.is_empty() && obj.values().all(|v| matches!(v, Value::Bool(_)));
                    (all_bool && !obj.values().any(Value::truthy)).then(|| "At least one option is required".to_owned())
                } else {
                    None
                }
            }
            "email" if !is_empty(value) => match value {
                Value::Str(s) if is_email(s) => None,
                _ => Some("Please enter a valid email".into()),
            },
            "url" if !is_empty(value) => match value {
                Value::Str(s) if is_url(s) => None,
                _ => Some("Please enter a valid URL".into()),
            },
            "numeric" if !is_empty(value) => match value {
                Value::Num(n) if !n.is_nan() => None,
                Value::Str(s) if !parse_float(s).is_nan() && !s.trim().is_empty() => None,
                _ => Some("Must be a number".into()),
            },
            "min" | "max" if !is_empty(value) => {
                let n = match value {
                    Value::Num(n) => *n,
                    other => parse_float(&other.js_string()),
                };
                let bound = number_arg(&rule.arg);
                if n.is_nan() {
                    None
                } else if rule.kind == "min" {
                    // NaN bounds fail, as `n >= NaN` is false in JavaScript.
                    (n.partial_cmp(&bound).is_none_or(|o| o.is_lt()))
                        .then(|| format!("Must be at least {}", js_number_string(bound)))
                } else {
                    (n.partial_cmp(&bound).is_none_or(|o| o.is_gt()))
                        .then(|| format!("Must be no more than {}", js_number_string(bound)))
                }
            }
            "minLength" | "maxLength" if !is_empty(value) => match value {
                Value::Str(s) => {
                    let bound = number_arg(&rule.arg);
                    let len = utf16_len(s) as f64;
                    if rule.kind == "minLength" {
                        (len.partial_cmp(&bound).is_none_or(|o| o.is_lt()))
                            .then(|| format!("Must be at least {} characters", js_number_string(bound)))
                    } else {
                        (len.partial_cmp(&bound).is_none_or(|o| o.is_gt()))
                            .then(|| format!("Must be no more than {} characters", js_number_string(bound)))
                    }
                }
                _ => None,
            },
            "pattern" if !is_empty(value) => match (value, &rule.arg) {
                // An invalid pattern passes, as a `new RegExp` that throws does.
                (Value::Str(s), Some(Value::Str(p))) => match Regex::new(p) {
                    Ok(re) if !re.is_match(s) => Some("Invalid format".into()),
                    _ => None,
                },
                _ => None,
            },
            // An empty value passes every rule but `required`; unknown rule types are skipped.
            _ => None,
        };
        if error.is_some() {
            return error;
        }
    }
    None
}

/// `/^[^\s@]+@[^\s@]+\.[^\s@]+$/`.
fn is_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else { return false };
    let ok = |part: &str| !part.is_empty() && !part.contains(char::is_whitespace) && !part.contains('@');
    if !ok(local) || domain.contains('@') || domain.contains(char::is_whitespace) {
        return false;
    }
    // `[^\s@]+\.[^\s@]+`: some dot with text on both sides.
    domain.char_indices().any(|(i, c)| c == '.' && i > 0 && i + 1 < domain.len())
}
