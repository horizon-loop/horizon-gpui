//! The expression tree (lang-core `parser/ast.ts`).

use std::rc::Rc;

use serde_json::{Value as Json, json};

use super::value::{Obj, Value};

/// What a `RuntimeRef` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefType {
    Query,
    Mutation,
}

impl RefType {
    pub fn as_str(self) -> &'static str {
        match self {
            RefType::Query => "query",
            RefType::Mutation => "mutation",
        }
    }
}

/// One expression node (lang-core `ASTNode`).
#[derive(Clone, Debug, PartialEq)]
pub enum Ast {
    /// A call: a component, a built-in or library function or action, `Query`/`Mutation`.
    Comp {
        name: String,
        args: Vec<Rc<Ast>>,
        /// The args by param name, set by the parser for library components and calls.
        mapped: Option<Vec<(String, Rc<Ast>)>>,
        /// An `@Name(...)` call whose name is not a built-in or action step.
        func: bool,
        /// A component call's id (lang-core `componentId`).
        component_id: Option<String>,
    },
    Str(Rc<str>),
    Num(f64),
    Bool(bool),
    Null,
    Arr(Vec<Rc<Ast>>),
    Obj(Vec<(String, Rc<Ast>)>),
    Ref(String),
    /// A reference that could not be resolved.
    Ph(String),
    StateRef(String),
    RuntimeRef { name: String, ref_type: RefType },
    BinOp { op: &'static str, left: Rc<Ast>, right: Rc<Ast> },
    Unary { op: &'static str, operand: Rc<Ast> },
    Ternary { cond: Rc<Ast>, then: Rc<Ast>, els: Rc<Ast> },
    Member { obj: Rc<Ast>, field: String },
    Index { obj: Rc<Ast>, index: Rc<Ast> },
    Assign { target: String, value: Rc<Ast> },
}

impl Ast {
    pub fn comp(name: impl Into<String>, args: Vec<Rc<Ast>>) -> Ast {
        Ast::Comp { name: name.into(), args, mapped: None, func: false, component_id: None }
    }

    /// The runtime expression kinds the parser keeps for the evaluator (lang-core `isRuntimeExpr`).
    pub fn is_runtime_expr(&self) -> bool {
        matches!(
            self,
            Ast::StateRef(_)
                | Ast::RuntimeRef { .. }
                | Ast::BinOp { .. }
                | Ast::Unary { .. }
                | Ast::Ternary { .. }
                | Ast::Member { .. }
                | Ast::Index { .. }
                | Ast::Assign { .. }
        )
    }

    /// Visits this node and every node under it, pre-order (lang-core `walkAST`).
    pub fn walk(&self, visit: &mut dyn FnMut(&Ast)) {
        visit(self);
        match self {
            Ast::Comp { args, mapped, .. } => {
                for a in args {
                    a.walk(visit);
                }
                for (_, a) in mapped.iter().flatten() {
                    a.walk(visit);
                }
            }
            Ast::Arr(els) => els.iter().for_each(|e| e.walk(visit)),
            Ast::Obj(entries) => entries.iter().for_each(|(_, v)| v.walk(visit)),
            Ast::BinOp { left, right, .. } => {
                left.walk(visit);
                right.walk(visit);
            }
            Ast::Unary { operand, .. } => operand.walk(visit),
            Ast::Ternary { cond, then, els } => {
                cond.walk(visit);
                then.walk(visit);
                els.walk(visit);
            }
            Ast::Member { obj, .. } => obj.walk(visit),
            Ast::Index { obj, index } => {
                obj.walk(visit);
                index.walk(visit);
            }
            Ast::Assign { value, .. } => value.walk(visit),
            _ => {}
        }
    }

    /// A literal's value (`[1, "a"]` → `[1, "a"]`); `None` for anything with a reference or call
    /// (lang-core `literalValue`).
    pub fn literal_value(&self) -> Option<Value> {
        Some(match self {
            Ast::Str(s) => Value::Str(s.clone()),
            Ast::Num(n) => Value::Num(*n),
            Ast::Bool(b) => Value::Bool(*b),
            Ast::Null => Value::Null,
            Ast::Arr(els) => Value::from(els.iter().map(|e| e.literal_value()).collect::<Option<Vec<_>>>()?),
            Ast::Obj(entries) => {
                let mut o = Obj::new();
                for (k, e) in entries {
                    o.insert(k.clone(), e.literal_value()?);
                }
                Value::from(o)
            }
            _ => return None,
        })
    }

    /// A value as a literal node (lang-core `toLiteralAST`).
    pub fn from_literal(value: &Value) -> Ast {
        match value {
            Value::Str(s) => Ast::Str(s.clone()),
            Value::Num(n) => Ast::Num(*n),
            Value::Bool(b) => Ast::Bool(*b),
            Value::Arr(items) => Ast::Arr(items.iter().map(|v| Rc::new(Ast::from_literal(v))).collect()),
            Value::Obj(obj) => Ast::Obj(obj.iter().map(|(k, v)| (k.clone(), Rc::new(Ast::from_literal(v)))).collect()),
            Value::Element(el) => Ast::Obj(
                value_entries(el).into_iter().map(|(k, v)| (k, Rc::new(Ast::from_literal(&v)))).collect(),
            ),
            Value::Ast(ast) => (**ast).clone(),
            Value::Assign(_) | Value::Plan(_) => match value.to_json() {
                Json::Object(map) => Ast::Obj(
                    map.iter().map(|(k, v)| (k.clone(), Rc::new(Ast::from_literal(&Value::from_json(v))))).collect(),
                ),
                _ => Ast::Null,
            },
            Value::Null | Value::Undefined => Ast::Null,
        }
    }

    /// The node as lang-core's JSON form (`{k: "Str", v: "x"}`).
    pub fn to_json(&self) -> Json {
        let list = |items: &[Rc<Ast>]| Json::Array(items.iter().map(|a| a.to_json()).collect());
        match self {
            Ast::Comp { name, args, mapped, func, component_id } => {
                let mut o = json!({ "k": "Comp", "name": name, "args": list(args) });
                if let Some(mapped) = mapped {
                    o["mappedProps"] = Json::Object(mapped.iter().map(|(k, v)| (k.clone(), v.to_json())).collect());
                }
                if *func {
                    o["fn"] = Json::Bool(true);
                }
                if let Some(id) = component_id {
                    o["componentId"] = Json::String(id.clone());
                }
                o
            }
            Ast::Str(s) => json!({ "k": "Str", "v": &**s }),
            Ast::Num(n) => json!({ "k": "Num", "v": super::value::json_number(*n) }),
            Ast::Bool(b) => json!({ "k": "Bool", "v": b }),
            Ast::Null => json!({ "k": "Null" }),
            Ast::Arr(els) => json!({ "k": "Arr", "els": list(els) }),
            Ast::Obj(entries) => {
                json!({ "k": "Obj", "entries": entries.iter().map(|(k, v)| json!([k, v.to_json()])).collect::<Vec<_>>() })
            }
            Ast::Ref(n) => json!({ "k": "Ref", "n": n }),
            Ast::Ph(n) => json!({ "k": "Ph", "n": n }),
            Ast::StateRef(n) => json!({ "k": "StateRef", "n": n }),
            Ast::RuntimeRef { name, ref_type } => json!({ "k": "RuntimeRef", "n": name, "refType": ref_type.as_str() }),
            Ast::BinOp { op, left, right } => json!({ "k": "BinOp", "op": op, "left": left.to_json(), "right": right.to_json() }),
            Ast::Unary { op, operand } => json!({ "k": "UnaryOp", "op": op, "operand": operand.to_json() }),
            Ast::Ternary { cond, then, els } => {
                json!({ "k": "Ternary", "cond": cond.to_json(), "then": then.to_json(), "else": els.to_json() })
            }
            Ast::Member { obj, field } => json!({ "k": "Member", "obj": obj.to_json(), "field": field }),
            Ast::Index { obj, index } => json!({ "k": "Index", "obj": obj.to_json(), "index": index.to_json() }),
            Ast::Assign { target, value } => json!({ "k": "Assign", "target": target, "value": value.to_json() }),
        }
    }
}

/// An element's fields as an object's members (what `{...element}` would copy).
fn value_entries(el: &super::value::Element) -> Vec<(String, Value)> {
    let mut out = vec![("type".to_owned(), Value::str("element"))];
    if let Some(id) = &el.statement_id {
        out.push(("statementId".into(), Value::str(id)));
    }
    out.push(("typeName".into(), Value::str(&el.type_name)));
    out.push(("props".into(), Value::from(el.props.clone())));
    out.push(("partial".into(), Value::Bool(el.partial)));
    out
}
