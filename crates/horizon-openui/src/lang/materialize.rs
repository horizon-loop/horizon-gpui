//! Schema-aware materialization: references resolved, component args named and checked, literals as values,
//! runtime expressions kept for the evaluator, in one pass (lang-core `parser/materialize.ts`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::ast::{Ast, RefType};
use super::builtins::{CallDef, CallKind, ParamDef, is_builtin, is_reserved_call};
use super::library::Catalog;
use super::validation::{Checked, Checks, Fallback, Issue, params_signature, resolve_invalid, validate};
use super::value::{Element, Obj, Value};

/// One materialization pass over a program's statements.
pub struct Ctx<'a> {
    pub syms: &'a HashMap<String, Rc<Ast>>,
    pub cat: &'a Catalog,
    pub checks: Checks<'a>,
    pub unres: Vec<String>,
    pub visited: HashSet<String>,
    /// Statements not reached yet, in statement order; what remains are orphans.
    pub unreached: Option<Vec<String>>,
    memo_value: HashMap<String, Value>,
    memo_expr: HashMap<String, Rc<Ast>>,
}

impl<'a> Ctx<'a> {
    pub fn new(syms: &'a HashMap<String, Rc<Ast>>, cat: &'a Catalog, partial: bool) -> Self {
        Ctx {
            syms,
            cat,
            checks: Checks::new(Some(cat), partial),
            unres: Vec::new(),
            visited: HashSet::new(),
            unreached: None,
            memo_value: HashMap::new(),
            memo_expr: HashMap::new(),
        }
    }

    /// Runs `f` with errors naming statement `id`.
    pub fn with_statement<R>(&mut self, id: &str, f: impl FnOnce(&mut Self) -> R) -> R {
        let prev = self.checks.statement.replace(id.to_owned());
        let out = f(self);
        self.checks.statement = prev;
        out
    }

    fn runtime_call(&self, name: &str) -> bool {
        self.cat.call(name).is_some() || is_reserved_call(name)
    }

    fn call_def(&self, name: &str) -> Option<CallDef> {
        self.cat.call(name).cloned()
    }
}

/// A component call: not an `@` function, built-in, `Query` or `Mutation`.
pub fn is_component_call(node: &Ast) -> bool {
    matches!(node, Ast::Comp { name, func: false, .. } if !is_builtin(name) && !is_reserved_call(name))
}

/// A value that needs runtime evaluation somewhere inside (lang-core `containsDynamicValue`).
pub fn contains_dynamic(v: &Value) -> bool {
    match v {
        Value::Ast(_) | Value::Assign(_) | Value::Plan(_) => true,
        Value::Arr(items) => items.iter().any(contains_dynamic),
        Value::Element(el) => el.has_dynamic_props.unwrap_or_else(|| el.props.values().any(contains_dynamic)),
        // A `{steps: [...]}` literal is evaluated too, so data cannot pose as custom action steps.
        Value::Obj(obj) => matches!(obj.get("steps"), Some(Value::Arr(_))) || obj.values().any(contains_dynamic),
        _ => false,
    }
}

/// The element tagged with the statement it came from; one already tagged with another statement (a shared node
/// reached through an alias, `b = a`) is copied.
pub fn with_statement_id(mut el: Rc<Element>, id: &str) -> Rc<Element> {
    if el.statement_id.as_deref().is_none_or(|s| s == id) {
        Rc::make_mut(&mut el).statement_id = Some(id.to_owned());
        return el;
    }
    let mut copy = (*el).clone();
    copy.statement_id = Some(id.to_owned());
    Rc::new(copy)
}

enum Mode {
    Value,
    Expr,
}

enum Resolved {
    Value(Value),
    Expr(Rc<Ast>),
}

fn resolve_ref(name: &str, cx: &mut Ctx, mode: Mode) -> Resolved {
    let Some(target) = cx.syms.get(name).cloned().filter(|_| !cx.visited.contains(name)) else {
        cx.unres.push(name.to_owned());
        return match mode {
            Mode::Expr => Resolved::Expr(Rc::new(Ast::Ph(name.to_owned()))),
            Mode::Value => Resolved::Value(Value::Null),
        };
    };
    if let Some(unreached) = &mut cx.unreached {
        unreached.retain(|s| s != name);
    }
    if let Ast::Comp { name: callee, .. } = &*target
        && is_reserved_call(callee)
    {
        let ref_type = if callee == "Mutation" { RefType::Mutation } else { RefType::Query };
        let node = Rc::new(Ast::RuntimeRef { name: name.to_owned(), ref_type });
        return match mode {
            Mode::Expr => Resolved::Expr(node),
            Mode::Value => Resolved::Value(Value::Ast(node)),
        };
    }
    match mode {
        Mode::Value => {
            if let Some(v) = cx.memo_value.get(name) {
                return Resolved::Value(v.clone());
            }
        }
        Mode::Expr => {
            if let Some(v) = cx.memo_expr.get(name) {
                return Resolved::Expr(v.clone());
            }
        }
    }
    cx.visited.insert(name.to_owned());
    let out = cx.with_statement(name, |cx| {
        let before = cx.unres.len();
        match mode {
            Mode::Value => {
                let mut v = materialize_value(&target, cx);
                if let Value::Element(el) = v {
                    v = Value::Element(with_statement_id(el, name));
                }
                if cx.unres.len() == before {
                    cx.memo_value.insert(name.to_owned(), v.clone());
                }
                Resolved::Value(v)
            }
            Mode::Expr => {
                let e = Rc::new(materialize_expr(&target, cx));
                if cx.unres.len() == before {
                    cx.memo_expr.insert(name.to_owned(), e.clone());
                }
                Resolved::Expr(e)
            }
        }
    });
    cx.visited.remove(name);
    out
}

/// `[Num 1, Ref x]` with params `[a, b]` → `{a: Num 1, b: Ref x}`; extra args dropped.
pub fn name_args(args: &[Rc<Ast>], params: &[ParamDef]) -> Vec<(String, Rc<Ast>)> {
    params.iter().zip(args).map(|(p, a)| (p.name.clone(), a.clone())).collect()
}

/// A library call's args named and checked: a literal that fails its schema is a `type-mismatch`, and the call
/// becomes null (a function) or a no-op (an action) when it cannot run (lang-core `mapCallArgs`).
fn map_call_args(name: &str, args: &[Rc<Ast>], def: &CallDef, cx: &mut Ctx) -> Option<Vec<(String, Rc<Ast>)>> {
    let params = &def.params;
    if args.len() > params.len() {
        cx.checks.push(name, "", Issue::ExcessArgs { declared: params.len(), got: args.len() });
    }
    let mut mapped = name_args(args, params);
    let mut invalid = false;
    let before = cx.checks.errors.len();
    for p in params {
        let arg = mapped.iter().find(|(k, _)| *k == p.name).map(|(_, a)| a.clone());
        let lit = match &arg {
            Some(a) => match a.literal_value() {
                Some(v) => v,
                None => continue,
            },
            None => Value::Undefined,
        };
        if lit.is_nullish() {
            if !p.required || p.default.is_some() {
                continue;
            }
            let signature = Some(params_signature(name, params));
            let issue = if arg.is_some() { Issue::NullRequired { signature } } else { Issue::MissingRequired { signature } };
            cx.checks.push(name, &format!("/{}", p.name), issue);
            invalid = true;
            continue;
        }
        let next = match validate(&lit, p.schema.as_ref(), name, &format!("/{}", p.name), &mut cx.checks) {
            Checked::Same => continue,
            Checked::New(v) => Some(v),
            Checked::Invalid => match resolve_invalid(p.required, p.default.as_ref()) {
                Fallback::Default(v) => Some(v),
                Fallback::Omit => None,
                Fallback::Invalid => {
                    invalid = true;
                    continue;
                }
            },
        };
        match next {
            Some(v) => {
                let node = Rc::new(Ast::from_literal(&v));
                if let Some(slot) = mapped.iter_mut().find(|(k, _)| *k == p.name) {
                    slot.1 = node;
                } else {
                    mapped.push((p.name.clone(), node));
                }
            }
            None => mapped.retain(|(k, _)| *k != p.name),
        }
    }
    // An action never runs with a value the model did not write.
    if def.kind == CallKind::Action && cx.checks.errors.len() > before {
        invalid = true;
    }
    (!invalid).then_some(mapped)
}

/// `@Percent(3, total)` → its args by name; an invalid library call is null, an invalid action an empty plan.
fn materialize_call(node: &Ast, cx: &mut Ctx, arg: &mut dyn FnMut(&Rc<Ast>, &mut Ctx) -> Rc<Ast>) -> Ast {
    let Ast::Comp { name, args, func, component_id, .. } = node else { return node.clone() };
    let args: Vec<Rc<Ast>> = args.iter().map(|a| arg(a, cx)).collect();
    let def = cx.call_def(name);
    let Some(def) = def.filter(|d| !d.lazy) else {
        return Ast::Comp { name: name.clone(), args, mapped: None, func: *func, component_id: component_id.clone() };
    };
    let mapped = if def.builtin { Some(name_args(&args, &def.params)) } else { map_call_args(name, &args, &def, cx) };
    match mapped {
        Some(mapped) => {
            Ast::Comp { name: name.clone(), args, mapped: Some(mapped), func: *func, component_id: component_id.clone() }
        }
        None if def.kind == CallKind::Action => Ast::comp("Action", vec![Rc::new(Ast::Arr(Vec::new()))]),
        None => Ast::Null,
    }
}

/// `@Each(array, item, template)`: the loop variable resolves inside the template.
fn materialize_lazy_builtin(node: &Ast, cx: &mut Ctx, scoped: &HashSet<String>) -> Option<Ast> {
    let Ast::Comp { name, args, mapped, func, component_id } = node else { return None };
    let def = cx.cat.call(name)?;
    if def.kind != CallKind::Function || !def.lazy || args.len() < 3 {
        return None;
    }
    let var = match &*args[1] {
        Ast::Ref(n) => n.clone(),
        Ast::Str(s) => s.to_string(),
        _ => return None,
    };
    if var.is_empty() {
        return None;
    }
    let mut inner = scoped.clone();
    inner.insert(var);
    let args = args
        .iter()
        .enumerate()
        .map(|(i, a)| if i == 1 { a.clone() } else { Rc::new(materialize_expr_in(a, cx, &inner)) })
        .collect();
    Some(Ast::Comp { name: name.clone(), args, mapped: mapped.clone(), func: *func, component_id: component_id.clone() })
}

fn materialize_expr_in(node: &Ast, cx: &mut Ctx, scoped: &HashSet<String>) -> Ast {
    let rec = |n: &Rc<Ast>, cx: &mut Ctx| Rc::new(materialize_expr_in(n, cx, scoped));
    match node {
        Ast::Ref(n) => {
            if scoped.contains(n) {
                return node.clone();
            }
            match resolve_ref(n, cx, Mode::Expr) {
                Resolved::Expr(e) => (*e).clone(),
                Resolved::Value(_) => Ast::Null,
            }
        }
        Ast::Comp { name, args, mapped, func, component_id } => {
            if *func && !cx.runtime_call(name) {
                cx.checks.push(name, "", Issue::UnknownFunction);
                return Ast::Null;
            }
            if let Some(lazy) = materialize_lazy_builtin(node, cx, scoped) {
                return lazy;
            }
            if cx.runtime_call(name) {
                return materialize_call(node, cx, &mut |a, cx| Rc::new(materialize_expr_in(a, cx, scoped)));
            }
            let args: Vec<Rc<Ast>> = args.iter().map(|a| rec(a, cx)).collect();
            if let Some(params) = cx.cat.component(name) {
                let mapped = name_args(&args, params);
                return Ast::Comp {
                    name: name.clone(),
                    args,
                    mapped: Some(mapped),
                    func: *func,
                    component_id: component_id.clone(),
                };
            }
            cx.checks.push(name, "", Issue::UnknownComponent { available: cx.cat.component_names() });
            Ast::Comp { name: name.clone(), args, mapped: mapped.clone(), func: *func, component_id: component_id.clone() }
        }
        Ast::Arr(els) => Ast::Arr(els.iter().map(|e| rec(e, cx)).collect()),
        Ast::Obj(entries) => Ast::Obj(entries.iter().map(|(k, v)| (k.clone(), rec(v, cx))).collect()),
        Ast::BinOp { op, left, right } => Ast::BinOp { op, left: rec(left, cx), right: rec(right, cx) },
        Ast::Unary { op, operand } => Ast::Unary { op, operand: rec(operand, cx) },
        Ast::Ternary { cond, then, els } => Ast::Ternary { cond: rec(cond, cx), then: rec(then, cx), els: rec(els, cx) },
        Ast::Member { obj, field } => Ast::Member { obj: rec(obj, cx), field: field.clone() },
        Ast::Index { obj, index } => Ast::Index { obj: rec(obj, cx), index: rec(index, cx) },
        Ast::Assign { target, value } => Ast::Assign { target: target.clone(), value: rec(value, cx) },
        _ => node.clone(),
    }
}

/// An expression normalized for the evaluator: references resolved, components' args named.
pub fn materialize_expr(node: &Ast, cx: &mut Ctx) -> Ast {
    materialize_expr_in(node, cx, &HashSet::new())
}

/// A statement's expression as a value: an element for a component, plain data for literals, an `Ast` for runtime
/// expressions and calls, null for what cannot render (lang-core `materializeValue`).
pub fn materialize_value(node: &Ast, cx: &mut Ctx) -> Value {
    match node {
        Ast::Ref(n) => match resolve_ref(n, cx, Mode::Value) {
            Resolved::Value(v) => v,
            Resolved::Expr(e) => Value::Ast(e),
        },
        Ast::Str(s) => Value::Str(s.clone()),
        Ast::Num(n) => Value::Num(*n),
        Ast::Bool(b) => Value::Bool(*b),
        Ast::Null | Ast::Ph(_) => Value::Null,
        Ast::Arr(els) => {
            let mut items = Vec::with_capacity(els.len());
            for e in els {
                if matches!(**e, Ast::Ph(_)) {
                    continue;
                }
                let v = materialize_value(e, cx);
                // An element that could not render, an unresolved reference: dropped from the list.
                if matches!(v, Value::Null) && matches!(**e, Ast::Comp { .. } | Ast::Ref(_)) {
                    continue;
                }
                items.push(v);
            }
            Value::from(items)
        }
        Ast::Obj(entries) => {
            let mut o = Obj::with_capacity(entries.len());
            for (k, v) in entries {
                let v = materialize_value(v, cx);
                o.insert(k.clone(), v);
            }
            Value::from(o)
        }
        Ast::Comp { name, args, func, component_id, .. } => {
            if *func && !cx.runtime_call(name) {
                cx.checks.push(name, "", Issue::UnknownFunction);
                return Value::Null;
            }
            if is_reserved_call(name) {
                cx.checks.push(name, "", Issue::InlineReserved);
                return Value::Null;
            }
            if cx.runtime_call(name) {
                if let Some(lazy) = materialize_lazy_builtin(node, cx, &HashSet::new()) {
                    return Value::Ast(Rc::new(lazy));
                }
                return Value::Ast(Rc::new(materialize_call(node, cx, &mut |a, cx| Rc::new(materialize_expr(a, cx)))));
            }
            let Some(params) = cx.cat.component(name).map(<[ParamDef]>::to_vec) else {
                cx.checks.push(name, "", Issue::UnknownComponent { available: cx.cat.component_names() });
                return Value::Null;
            };
            materialize_component(name, args, &params, component_id.clone(), cx)
        }
        other if other.is_runtime_expr() => Value::Ast(Rc::new(materialize_expr(other, cx))),
        other => Value::Ast(Rc::new(other.clone())),
    }
}

fn materialize_component(
    name: &str,
    args: &[Rc<Ast>],
    params: &[ParamDef],
    component_id: Option<String>,
    cx: &mut Ctx,
) -> Value {
    let mut props = Obj::with_capacity(params.len());
    // A required prop holding invalid data with no default drops the component.
    let mut drop = false;
    for (param, arg) in params.iter().zip(args) {
        let value = materialize_value(arg, cx);
        props.insert(param.name.clone(), value.clone());
        if param.schema.is_none() {
            continue;
        }
        match validate(&value, param.schema.as_ref(), name, &format!("/{}", param.name), &mut cx.checks) {
            Checked::Same => {}
            Checked::New(v) => props.insert(param.name.clone(), v),
            Checked::Invalid => match resolve_invalid(param.required, param.default.as_ref()) {
                Fallback::Default(v) => props.insert(param.name.clone(), v),
                Fallback::Omit => {
                    props.remove(&param.name);
                }
                Fallback::Invalid => drop = true,
            },
        }
    }
    if args.len() > params.len() {
        cx.checks.push(name, "", Issue::ExcessArgs { declared: params.len(), got: args.len() });
    }
    let missing: Vec<&ParamDef> =
        params.iter().filter(|p| p.required && props.get(&p.name).is_none_or(|v| matches!(v, Value::Null))).collect();
    let mut still_invalid = Vec::new();
    for p in missing {
        match &p.default {
            Some(d) => props.insert(p.name.clone(), Value::from_json(d)),
            None => still_invalid.push(p),
        }
    }
    if !still_invalid.is_empty() {
        for p in still_invalid {
            let signature = Some(params_signature(name, params));
            let issue = if props.contains_key(&p.name) {
                Issue::NullRequired { signature }
            } else {
                Issue::MissingRequired { signature }
            };
            cx.checks.push(name, &format!("/{}", p.name), issue);
        }
        return Value::Null;
    }
    if drop {
        return Value::Null;
    }
    let dynamic = props.values().any(contains_dynamic);
    Value::Element(Rc::new(Element {
        type_name: name.to_owned(),
        props,
        statement_id: None,
        component_id,
        partial: cx.checks.partial,
        has_dynamic_props: Some(dynamic),
    }))
}
