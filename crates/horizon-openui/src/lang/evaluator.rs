//! The evaluator: runtime expressions to values, and element props with two-way bindings kept
//! (lang-core `runtime/evaluator.ts`, `evaluate-prop.ts`, `evaluate-tree.ts`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Map, Value as Json};

use super::ast::Ast;
use super::builtins::{builtin_params, call_builtin, is_builtin_function, is_builtin_step};
use super::error::{ErrorCode, ErrorSource, OpenUiError};
use super::library::{Library, RuntimeFunction};
use super::validation::{Checks, schema_default, validate};
use super::value::{Assign, Element, Obj, Plan, Step, Value};

/// What evaluation reads (lang-core `EvaluationContext`).
#[derive(Clone, Copy)]
pub struct EvalContext<'a> {
    /// A `$variable` from the store.
    pub get_state: &'a dyn Fn(&str) -> Value,
    /// A query's or mutation's current value (and a loop variable inside `@Each`).
    pub resolve_ref: &'a dyn Fn(&str) -> Value,
    /// `$value` while a binding writes the user's input.
    pub extra_scope: Option<&'a Obj>,
    /// Library functions with their implementations.
    pub functions: Option<&'a HashMap<String, RuntimeFunction>>,
    /// Custom actions: the schema's `actions`.
    pub actions: Option<&'a Map<String, Json>>,
    /// Where a failed library call reports.
    pub report_error: Option<&'a dyn Fn(String)>,
}

fn no_value(_: &str) -> Value {
    Value::Null
}

impl EvalContext<'static> {
    /// A context that reads nothing: every state and reference is null.
    pub fn empty() -> EvalContext<'static> {
        EvalContext {
            get_state: &no_value,
            resolve_ref: &no_value,
            extra_scope: None,
            functions: None,
            actions: None,
            report_error: None,
        }
    }
}

/// An expression's value. `schema` (the library) makes component calls keep their two-way bindings.
pub fn evaluate(node: &Ast, cx: &EvalContext, schema: Option<&Library>) -> Value {
    match node {
        Ast::Str(s) => Value::Str(s.clone()),
        Ast::Num(n) => Value::Num(*n),
        Ast::Bool(b) => Value::Bool(*b),
        Ast::Null | Ast::Ph(_) => Value::Null,
        Ast::StateRef(n) => match cx.extra_scope.and_then(|s| s.get(n)).filter(|v| !v.is_nullish()) {
            Some(v) => v.clone(),
            None => (cx.get_state)(n),
        },
        Ast::Ref(n) | Ast::RuntimeRef { name: n, .. } => (cx.resolve_ref)(n),
        Ast::Arr(els) => Value::from(els.iter().map(|e| evaluate(e, cx, None)).collect::<Vec<_>>()),
        Ast::Obj(entries) => {
            Value::from(entries.iter().map(|(k, v)| (k.clone(), evaluate(v, cx, None))).collect::<Obj>())
        }
        Ast::Comp { .. } => evaluate_call(node, cx, schema),
        Ast::BinOp { op, left, right } => binop(op, left, right, cx),
        Ast::Unary { op, operand } => match *op {
            "!" => Value::Bool(!evaluate(operand, cx, None).truthy()),
            "-" => Value::Num(-evaluate(operand, cx, None).to_number()),
            _ => Value::Null,
        },
        Ast::Ternary { cond, then, els } => {
            if evaluate(cond, cx, None).truthy() {
                evaluate(then, cx, None)
            } else {
                evaluate(els, cx, None)
            }
        }
        Ast::Member { obj, field } => {
            let obj = evaluate(obj, cx, None);
            match &obj {
                v if v.is_nullish() => Value::Null,
                Value::Arr(items) if field == "length" => Value::Num(items.len() as f64),
                // Array pluck: the field of every item.
                Value::Arr(items) => Value::from(
                    items
                        .iter()
                        .map(|item| {
                            let v = if item.is_nullish() { Value::Undefined } else { item.get(field) };
                            if v.is_nullish() { Value::Null } else { v }
                        })
                        .collect::<Vec<_>>(),
                ),
                other => other.get(field),
            }
        }
        Ast::Index { obj, index } => {
            let obj = evaluate(obj, cx, None);
            let idx = evaluate(index, cx, None);
            if obj.is_nullish() || idx.is_nullish() {
                return Value::Null;
            }
            match &obj {
                Value::Arr(items) => {
                    let i = idx.to_number();
                    if i >= 0.0 && i.fract() == 0.0 {
                        items.get(i as usize).cloned().unwrap_or_default()
                    } else {
                        Value::Undefined
                    }
                }
                other => other.get(&idx.js_string()),
            }
        }
        Ast::Assign { target, value } => Value::Assign(Rc::new(Assign { target: target.clone(), expr: value.clone() })),
    }
}

fn binop(op: &str, left: &Ast, right: &Ast, cx: &EvalContext) -> Value {
    if op == "&&" {
        let l = evaluate(left, cx, None);
        return if l.truthy() { evaluate(right, cx, None) } else { l };
    }
    if op == "||" {
        let l = evaluate(left, cx, None);
        return if l.truthy() { l } else { evaluate(right, cx, None) };
    }
    let l = evaluate(left, cx, None);
    let r = evaluate(right, cx, None);
    let text = |v: &Value| if v.is_nullish() { String::new() } else { v.js_string() };
    match op {
        "+" if matches!(l, Value::Str(_)) || matches!(r, Value::Str(_)) => Value::from(text(&l) + &text(&r)),
        "+" => Value::Num(l.to_number() + r.to_number()),
        "-" => Value::Num(l.to_number() - r.to_number()),
        "*" => Value::Num(l.to_number() * r.to_number()),
        // Division by zero is 0, not Infinity or NaN.
        "/" => Value::Num(if r.to_number() == 0.0 { 0.0 } else { l.to_number() / r.to_number() }),
        "%" => Value::Num(if r.to_number() == 0.0 { 0.0 } else { l.to_number() % r.to_number() }),
        "==" => Value::Bool(l.loose_eq(&r)),
        "!=" => Value::Bool(!l.loose_eq(&r)),
        ">" => Value::Bool(l.to_number() > r.to_number()),
        "<" => Value::Bool(l.to_number() < r.to_number()),
        ">=" => Value::Bool(l.to_number() >= r.to_number()),
        "<=" => Value::Bool(l.to_number() <= r.to_number()),
        _ => Value::Null,
    }
}

/// `@Percent(done, 10)` → `{part: 3, total: 10}`: the args by name (from the parser, else by `params`), evaluated.
fn evaluate_args(node: &Ast, cx: &EvalContext, params: &[String]) -> Obj {
    let Ast::Comp { args, mapped, .. } = node else { return Obj::new() };
    let named: Vec<(String, Rc<Ast>)> = match mapped {
        Some(m) => m.clone(),
        None => params.iter().zip(args).map(|(p, a)| (p.clone(), a.clone())).collect(),
    };
    named.into_iter().map(|(k, a)| (k, evaluate(&a, cx, None))).collect()
}

fn param_names(schema: &Json) -> Vec<String> {
    schema.get("properties").and_then(Json::as_object).map(|p| p.keys().cloned().collect()).unwrap_or_default()
}

fn required(schema: &Json) -> Vec<&str> {
    schema.get("required").and_then(Json::as_array).map(|r| r.iter().filter_map(Json::as_str).collect()).unwrap_or_default()
}

/// A library call's args; an explicit null for an optional param is left out, so its default applies.
fn call_args(node: &Ast, cx: &EvalContext, params: &Json) -> Obj {
    let mut args = evaluate_args(node, cx, &param_names(params));
    let req = required(params);
    let drop: Vec<String> =
        args.iter().filter(|(k, v)| matches!(v, Value::Null) && !req.contains(&k.as_str())).map(|(k, _)| k.clone()).collect();
    for k in drop {
        args.remove(&k);
    }
    args
}

/// A value checked against its schema; each error is reported as `@name: ...`. Strict: any error is invalid.
fn check_value(value: &Value, schema: &Json, name: &str, path: &str, cx: &EvalContext, strict: bool) -> Option<Value> {
    let mut checks = Checks::new(None, false);
    let checked = validate(value, Some(schema), name, path, &mut checks);
    if let Some(report) = cx.report_error {
        for e in &checks.errors {
            report(format!("@{name}: {}", e.message));
        }
    }
    if strict && !checks.errors.is_empty() {
        return None;
    }
    checked.into_value(value)
}

/// A required arg is null with no default: the call is skipped.
fn misses_required(args: &Obj, params: &Json) -> bool {
    let props = params.get("properties");
    required(params)
        .into_iter()
        .any(|key| args.get(key).is_none_or(Value::is_nullish) && schema_default(props.and_then(|p| p.get(key))).is_none())
}

fn call_function(name: &str, def: &RuntimeFunction, node: &Ast, cx: &EvalContext) -> Value {
    let raw = call_args(node, cx, &def.params);
    if misses_required(&raw, &def.params) {
        return Value::Null;
    }
    let raw = Value::from(raw);
    let Some(args) = check_value(&raw, &def.params, name, "", cx, false) else { return Value::Null };
    let args = args.as_obj().cloned().unwrap_or_default();
    let result = match (def.imp)(&args) {
        Ok(v) => v,
        Err(message) => {
            if let Some(report) = cx.report_error {
                report(format!("@{name} threw: {message}"));
            }
            return Value::Null;
        }
    };
    let Some(returns) = &def.returns else { return result };
    match check_value(&result, returns, name, "/returns", cx, false) {
        Some(v) if !matches!(v, Value::Undefined) => v,
        _ => Value::Null,
    }
}

fn evaluate_call(node: &Ast, cx: &EvalContext, schema: Option<&Library>) -> Value {
    let Ast::Comp { name, args, mapped, component_id, .. } = node else { return Value::Null };
    if is_builtin_function(name) {
        if name == "Each" {
            return evaluate_each(args, cx, schema);
        }
        let params: Vec<String> = builtin_params(name).into_iter().map(|p| p.name).collect();
        return call_builtin(name, &evaluate_args(node, cx, &params));
    }
    if is_builtin_step(name) {
        return Value::Plan(Rc::new(evaluate_action_call(name, node, args, cx)));
    }
    if let Some(def) = cx.functions.and_then(|f| f.get(name)) {
        return call_function(name, def, node, cx);
    }
    if let Some(def) = cx.actions.and_then(|a| a.get(name)) {
        // Any invalid arg gives an empty plan, a no-op: an action never runs with a default the model did not pick.
        let params = def.get("params").cloned().unwrap_or(Json::Null);
        let args = call_args(node, cx, &params);
        if misses_required(&args, &params) {
            return Value::Plan(Rc::new(Plan::default()));
        }
        let Some(params) = check_value(&Value::from(args), &params, name, "", cx, true) else {
            return Value::Plan(Rc::new(Plan::default()));
        };
        let params = params.as_obj().cloned().unwrap_or_default();
        return Value::Plan(Rc::new(Plan { steps: vec![Step::Custom { name: name.clone(), params }] }));
    }
    let Some(mapped) = mapped else { return Value::Null };
    let mut props = Obj::with_capacity(mapped.len());
    for (key, val) in mapped {
        let reactive = schema.is_some_and(|lib| lib.is_bindable(name, key));
        let v = match &**val {
            Ast::StateRef(n) if reactive => binding(n),
            Ast::StateRef(n) if schema.is_some() => (cx.get_state)(n),
            Ast::StateRef(_) => Value::Ast(val.clone()),
            _ => evaluate(val, cx, schema),
        };
        props.insert(key.clone(), v);
    }
    if let Some(lib) = schema {
        for v in props.values_mut() {
            match v {
                Value::Element(el) => *v = Value::Element(evaluate_element_inline(el, cx, lib)),
                Value::Arr(items) => {
                    *v = Value::from(
                        items
                            .iter()
                            .map(|item| match item {
                                Value::Element(el) => Value::Element(evaluate_element_inline(el, cx, lib)),
                                other => other.clone(),
                            })
                            .collect::<Vec<_>>(),
                    );
                }
                _ => {}
            }
        }
    }
    Value::Element(Rc::new(Element {
        type_name: name.clone(),
        props,
        statement_id: None,
        component_id: component_id.clone(),
        partial: false,
        has_dynamic_props: Some(true),
    }))
}

/// A two-way prop bound to `$name`: writes evaluate `$name = $value`.
fn binding(target: &str) -> Value {
    Value::Assign(Rc::new(Assign { target: target.to_owned(), expr: Rc::new(Ast::StateRef("$value".into())) }))
}

/// A binding's current value where a prop is not two-way (lang-core `stripReactiveAssign`).
pub fn strip_assign(value: &Value, cx: &EvalContext) -> Value {
    match value {
        Value::Assign(a) => non_null((cx.get_state)(&a.target)),
        other => other.clone(),
    }
}

fn non_null(v: Value) -> Value {
    if v.is_nullish() { Value::Null } else { v }
}

/// Plans and stray step objects flattened into one plan; other values are dropped.
fn flatten_plans(values: &[Value]) -> Plan {
    let mut steps = Vec::new();
    for v in values {
        match v {
            Value::Plan(plan) => steps.extend(plan.steps.iter().cloned()),
            Value::Obj(obj) if matches!(obj.get("steps"), Some(Value::Arr(_))) => {
                if let Some(Value::Arr(items)) = obj.get("steps") {
                    steps.extend(items.iter().cloned().map(Step::Data));
                }
            }
            Value::Obj(obj) if obj.contains_key("type") => steps.push(Step::Data(v.clone())),
            Value::Element(_) => steps.push(Step::Data(v.clone())),
            _ => {}
        }
    }
    own_plan(Plan { steps })
}

/// A data step posing as a custom action (`{type: "custom_action"}`): only a real call makes one.
fn forged(step: &Value) -> bool {
    step.get("type").as_str() == Some("custom_action")
}

fn own_plan(plan: Plan) -> Plan {
    if !plan.steps.iter().any(|s| matches!(s, Step::Data(d) if forged(d))) {
        return plan;
    }
    Plan { steps: plan.steps.into_iter().filter(|s| !matches!(s, Step::Data(d) if forged(d))).collect() }
}

/// lang-core `ownSteps` on an evaluated prop: a plan read from data loses the custom steps no call made. A data
/// object with a `steps` list keeps its other fields.
pub fn own_steps(value: Value) -> Value {
    match &value {
        Value::Plan(plan) if plan.steps.iter().any(|s| matches!(s, Step::Data(d) if forged(d))) => {
            Value::Plan(Rc::new(own_plan((**plan).clone())))
        }
        Value::Obj(obj) => match obj.get("steps") {
            Some(Value::Arr(steps)) if steps.iter().any(forged) => {
                let mut copy = (**obj).clone();
                copy.insert("steps", Value::from(steps.iter().filter(|s| !forged(s)).cloned().collect::<Vec<_>>()));
                Value::from(copy)
            }
            _ => value,
        },
        _ => value,
    }
}

/// A step call is a one-step plan, an invalid step an empty plan; `Action([...])` flattens.
fn evaluate_action_call(name: &str, node: &Ast, args: &[Rc<Ast>], cx: &EvalContext) -> Plan {
    if name == "Action" {
        let list = args.first().map_or(Value::from(Vec::new()), |a| evaluate(a, cx, None));
        return flatten_plans(list.as_array().unwrap_or(&[]));
    }
    let text = |v: Option<&Value>| v.filter(|v| !v.is_nullish()).map(Value::js_string).unwrap_or_default();
    let step = match name {
        "ToAssistant" => {
            let a = evaluate_args(node, cx, &["message".into(), "context".into()]);
            Some(Step::ToAssistant {
                message: text(a.get("message")),
                context: a.get("context").filter(|v| !v.is_nullish()).cloned(),
            })
        }
        "OpenUrl" => {
            let a = evaluate_args(node, cx, &["url".into()]);
            Some(Step::OpenUrl { url: text(a.get("url")) })
        }
        "Run" => match args.first().map(|a| &**a) {
            Some(Ast::RuntimeRef { name, ref_type }) => Some(Step::Run { statement_id: name.clone(), ref_type: *ref_type }),
            _ => None,
        },
        "Set" => match (args.first().map(|a| &**a), args.get(1)) {
            (Some(Ast::StateRef(target)), Some(value)) => Some(Step::Set { target: target.clone(), value: value.clone() }),
            _ => None,
        },
        "Reset" => {
            let targets: Vec<String> =
                args.iter().filter_map(|a| if let Ast::StateRef(n) = &**a { Some(n.clone()) } else { None }).collect();
            (!targets.is_empty()).then_some(Step::Reset { targets })
        }
        _ => None,
    };
    Plan { steps: step.into_iter().collect() }
}

/// Every `Ref(var)` in `node` as the literal `value`, so deferred steps keep the loop item.
fn substitute(node: &Rc<Ast>, var: &str, value: &Value) -> Rc<Ast> {
    let sub = |n: &Rc<Ast>| substitute(n, var, value);
    Rc::new(match &**node {
        Ast::Ref(n) if n == var => Ast::from_literal(value),
        Ast::Member { obj, field } => {
            let obj = sub(obj);
            if let Ast::Obj(entries) = &*obj
                && let Some((_, v)) = entries.iter().find(|(k, _)| k == field)
            {
                return v.clone();
            }
            Ast::Member { obj, field: field.clone() }
        }
        Ast::Index { obj, index } => Ast::Index { obj: sub(obj), index: sub(index) },
        Ast::BinOp { op, left, right } => Ast::BinOp { op, left: sub(left), right: sub(right) },
        Ast::Unary { op, operand } => Ast::Unary { op, operand: sub(operand) },
        Ast::Ternary { cond, then, els } => Ast::Ternary { cond: sub(cond), then: sub(then), els: sub(els) },
        Ast::Arr(els) => Ast::Arr(els.iter().map(sub).collect()),
        Ast::Obj(entries) => Ast::Obj(entries.iter().map(|(k, v)| (k.clone(), sub(v))).collect()),
        Ast::Comp { name, args, mapped, func, component_id } => Ast::Comp {
            name: name.clone(),
            args: args.iter().map(sub).collect(),
            mapped: mapped.as_ref().map(|m| m.iter().map(|(k, v)| (k.clone(), sub(v))).collect()),
            func: *func,
            component_id: component_id.clone(),
        },
        Ast::Assign { target, value: v } => Ast::Assign { target: target.clone(), value: sub(v) },
        _ => return node.clone(),
    })
}

/// `@Each(array, item, template)`: the template once per item.
fn evaluate_each(args: &[Rc<Ast>], cx: &EvalContext, schema: Option<&Library>) -> Value {
    if args.len() < 3 {
        return Value::from(Vec::new());
    }
    let arr = evaluate(&args[0], cx, None);
    let Value::Arr(items) = &arr else { return Value::from(Vec::new()) };
    let var = match &*args[1] {
        Ast::Ref(n) => n.clone(),
        Ast::Str(s) => s.to_string(),
        _ => return Value::from(Vec::new()),
    };
    if var.is_empty() {
        return Value::from(Vec::new());
    }
    let out = items
        .iter()
        .map(|item| {
            let template = substitute(&args[2], &var, item);
            let resolve = |name: &str| if name == var { item.clone() } else { (cx.resolve_ref)(name) };
            let child = EvalContext { resolve_ref: &resolve, ..*cx };
            let result = evaluate(&template, &child, schema);
            match (&result, schema) {
                (Value::Element(el), Some(lib)) => Value::Element(evaluate_element_inline(el, &child, lib)),
                _ => result,
            }
        })
        .collect::<Vec<_>>();
    Value::from(out)
}

/// How prop evaluation goes into a nested element.
enum Nested<'a> {
    /// lang-core `evaluateElementInline`: the same context.
    Inline(&'a Library),
    /// lang-core `evaluateElementProps`: each element reports its own runtime errors.
    Tree(&'a Tree<'a>),
}

/// One tree evaluation: the library and where runtime errors go.
pub struct Tree<'a> {
    pub cx: EvalContext<'a>,
    pub library: &'a Library,
    pub errors: &'a RefCell<Vec<OpenUiError>>,
}

fn into_element(el: &Rc<Element>, cx: &EvalContext, into: &Nested) -> Rc<Element> {
    match into {
        Nested::Inline(lib) => evaluate_element_inline(el, cx, lib),
        Nested::Tree(tree) => evaluate_element_props(el, tree),
    }
}

fn evaluate_element_inline(el: &Rc<Element>, cx: &EvalContext, lib: &Library) -> Rc<Element> {
    if el.has_dynamic_props == Some(false) {
        return el.clone();
    }
    let mut props = Obj::with_capacity(el.props.len());
    for (key, value) in el.props.iter() {
        let reactive = lib.is_bindable(&el.type_name, key);
        props.insert(key.clone(), evaluate_prop(value, cx, reactive, &Nested::Inline(lib)));
    }
    Rc::new(Element { props, ..(**el).clone() })
}

/// One prop's value with two-way bindings kept on `reactive` props (lang-core `evaluatePropCore`).
fn evaluate_prop(value: &Value, cx: &EvalContext, reactive: bool, into: &Nested) -> Value {
    let lib = match into {
        Nested::Inline(lib) => *lib,
        Nested::Tree(tree) => tree.library,
    };
    let result = match value {
        Value::Assign(a) if !reactive => non_null((cx.get_state)(&a.target)),
        Value::Ast(ast) => match &**ast {
            Ast::StateRef(n) if reactive => binding(n),
            _ => match evaluate(ast, cx, Some(lib)) {
                Value::Element(el) => Value::Element(into_element(&el, cx, into)),
                Value::Arr(items) => Value::from(
                    items
                        .iter()
                        .map(|item| match item {
                            Value::Element(el) => Value::Element(into_element(el, cx, into)),
                            other => other.clone(),
                        })
                        .collect::<Vec<_>>(),
                ),
                Value::Assign(a) if !reactive => non_null((cx.get_state)(&a.target)),
                other => other,
            },
        },
        Value::Arr(items) => {
            Value::from(items.iter().map(|v| evaluate_prop(v, cx, reactive, into)).collect::<Vec<_>>())
        }
        Value::Element(el) => Value::Element(into_element(el, cx, into)),
        v if v.is_plan_like() => v.clone(),
        Value::Obj(obj) if obj.values().any(|v| v.type_of() == "object" && !matches!(v, Value::Null)) => Value::from(
            obj.iter().map(|(k, v)| (k.clone(), evaluate_prop(v, cx, reactive, into))).collect::<Obj>(),
        ),
        other => other.clone(),
    };
    if result.is_plan_like() { own_steps(result) } else { result }
}

/// An element with every prop evaluated (lang-core `evaluateElementProps`). A failed library call inside a prop is
/// reported as a `runtime-error` naming the element and the prop.
pub fn evaluate_element_props(el: &Rc<Element>, tree: &Tree) -> Rc<Element> {
    if el.has_dynamic_props == Some(false) {
        return el.clone();
    }
    let key = RefCell::new(String::new());
    let report = |message: String| {
        let key = key.borrow();
        let mut error = OpenUiError::new(
            ErrorSource::Runtime,
            ErrorCode::RuntimeError,
            format!("Evaluating prop \"{key}\" on {} failed: {message}", el.type_name),
        );
        error.component = Some(el.type_name.clone());
        error.statement_id = el.statement_id.clone();
        error.hint = Some(format!("Check the expression used for prop \"{key}\""));
        tree.errors.borrow_mut().push(error);
    };
    let reporting = tree.cx.functions.is_some() || tree.cx.actions.is_some();
    let cx = if reporting { EvalContext { report_error: Some(&report), ..tree.cx } } else { tree.cx };
    let mut props = Obj::with_capacity(el.props.len());
    for (k, value) in el.props.iter() {
        *key.borrow_mut() = k.clone();
        let reactive = tree.library.is_bindable(&el.type_name, k);
        props.insert(k.clone(), evaluate_prop(value, &cx, reactive, &Nested::Tree(tree)));
    }
    Rc::new(Element { props, ..(**el).clone() })
}

/// The evaluated root: `root`, or the component a runtime entry picks (`root = $t ? A : B`); a runtime entry that is
/// not a component reports `no-root`.
pub fn evaluate_root(
    root: Option<&Rc<Element>>,
    expression: Option<&Rc<Ast>>,
    tree: &Tree,
) -> Option<Rc<Element>> {
    if let Some(root) = root {
        return Some(evaluate_element_props(root, tree));
    }
    let expression = expression?;
    if let Value::Element(el) = evaluate(expression, &tree.cx, Some(tree.library)) {
        return Some(evaluate_element_props(&el, tree));
    }
    let mut error =
        OpenUiError::new(ErrorSource::Runtime, ErrorCode::NoRoot, "root does not evaluate to a component");
    error.statement_id = Some("root".into());
    tree.errors.borrow_mut().push(error);
    None
}

/// The value a binding writes for the user's `input` (lang-core `resolveStateField` setValue).
pub fn binding_value(assign: &Assign, input: Value, cx: &EvalContext) -> Value {
    let mut scope = Obj::new();
    scope.insert("$value", input);
    evaluate(&assign.expr, &EvalContext { extra_scope: Some(&scope), ..*cx }, None)
}
