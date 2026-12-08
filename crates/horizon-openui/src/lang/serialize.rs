//! An element tree back to OpenUI Lang (lang-core `parser/serialize.ts`).

use std::collections::HashSet;

use super::ast::Ast;
use super::library::Catalog;
use super::value::{Element, Value, js_number_string, json_string};

fn precedence(op: &str) -> u8 {
    match op {
        "||" => 2,
        "&&" => 3,
        "==" | "!=" => 4,
        ">" | "<" | ">=" | "<=" => 5,
        "+" | "-" => 6,
        "*" | "/" | "%" => 7,
        _ => 0,
    }
}

fn is_identifier(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// An expression as source; registry calls (built-ins, library functions and actions, but `Action`) get their `@`.
pub fn serialize_ast(node: &Ast, cat: &Catalog) -> String {
    match node {
        Ast::Str(s) => json_string(s),
        Ast::Num(n) => js_number_string(*n),
        Ast::Bool(b) => b.to_string(),
        Ast::Null => "null".into(),
        Ast::Ph(n) | Ast::StateRef(n) | Ast::Ref(n) | Ast::RuntimeRef { name: n, .. } => n.clone(),
        Ast::Arr(els) => format!("[{}]", els.iter().map(|e| serialize_ast(e, cat)).collect::<Vec<_>>().join(", ")),
        Ast::Obj(entries) => format!(
            "{{{}}}",
            entries
                .iter()
                .map(|(k, v)| {
                    let key = if is_identifier(k) { k.clone() } else { json_string(k) };
                    format!("{key}: {}", serialize_ast(v, cat))
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Ast::BinOp { op, left, right } => {
            let p = precedence(op);
            format!("{} {op} {}", operand(left, p, cat), operand(right, p + 1, cat))
        }
        Ast::Unary { op, operand: inner } => format!("{op}{}", operand(inner, 8, cat)),
        Ast::Ternary { cond, then, els } => {
            format!("{} ? {} : {}", operand(cond, 2, cat), operand(then, 2, cat), operand(els, 2, cat))
        }
        Ast::Member { obj, field } => format!("{}.{field}", operand(obj, 9, cat)),
        Ast::Index { obj, index } => format!("{}[{}]", operand(obj, 9, cat), serialize_ast(index, cat)),
        Ast::Assign { target, value } => format!("{target} = {}", serialize_ast(value, cat)),
        Ast::Comp { name, args, .. } => {
            let args = args.iter().map(|a| serialize_ast(a, cat)).collect::<Vec<_>>().join(", ");
            if cat.call(name).is_some() && name != "Action" { format!("@{name}({args})") } else { format!("{name}({args})") }
        }
    }
}

fn operand(node: &Ast, min: u8, cat: &Catalog) -> String {
    let inner = serialize_ast(node, cat);
    let prec = match node {
        Ast::Ternary { .. } => 1,
        Ast::BinOp { op, .. } => precedence(op),
        Ast::Unary { .. } => 8,
        _ => 10,
    };
    if prec < min { format!("({inner})") } else { inner }
}

struct Collector {
    statements: Vec<(String, String)>,
    registered: HashSet<String>,
}

fn serialize_value(value: &Value, cat: &Catalog, out: &mut Collector) -> String {
    match value {
        Value::Undefined | Value::Null => "null".into(),
        Value::Str(s) => json_string(s),
        Value::Num(n) => js_number_string(*n),
        Value::Bool(b) => b.to_string(),
        Value::Element(el) => match &el.statement_id {
            Some(id) => {
                if !out.registered.contains(id) {
                    let expr = serialize_element(el, cat, out);
                    if out.registered.insert(id.clone()) {
                        out.statements.push((id.clone(), format!("{id} = {expr}")));
                    }
                }
                id.clone()
            }
            None => serialize_element(el, cat, out),
        },
        Value::Ast(ast) => serialize_ast(ast, cat),
        Value::Arr(items) => {
            format!("[{}]", items.iter().map(|v| serialize_value(v, cat, out)).collect::<Vec<_>>().join(", "))
        }
        Value::Obj(obj) => format!(
            "{{{}}}",
            obj.iter().map(|(k, v)| format!("{k}: {}", serialize_value(v, cat, out))).collect::<Vec<_>>().join(", ")
        ),
        other => serialize_value(&Value::from_json(&other.to_json()), cat, out),
    }
}

fn serialize_element(el: &Element, cat: &Catalog, out: &mut Collector) -> String {
    let Some(params) = cat.component(&el.type_name) else {
        let args: Vec<String> = el.props.values().map(|v| serialize_value(v, cat, out)).collect();
        return format!("{}({})", el.type_name, args.join(", "));
    };
    let mut args: Vec<String> =
        params.iter().map(|p| serialize_value(el.props.get(&p.name).unwrap_or(&Value::Undefined), cat, out)).collect();
    // Trailing nulls of optional params are left out.
    while let Some(last) = args.last() {
        if last != "null" || params.get(args.len() - 1).is_none_or(|p| p.required) {
            break;
        }
        args.pop();
    }
    format!("{}({})", el.type_name, args.join(", "))
}

/// The tree as OpenUI Lang (lang-core `jsonToOpenUI`): the root statement first, then each named element.
pub fn to_openui(root: &Element, cat: &Catalog) -> String {
    let mut out = Collector { statements: Vec::new(), registered: HashSet::new() };
    let expr = serialize_element(root, cat, &mut out);
    let root_id = root.statement_id.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| "root".into());
    let mut lines = vec![format!("{root_id} = {expr}")];
    lines.extend(out.statements.into_iter().filter(|(id, _)| *id != root_id).map(|(_, text)| text));
    lines.join("\n")
}
