//! A component library from its `LibrarySpec` JSON (lang-core `library.toSpec()`, `compileSchema`): the parser's
//! catalog of components and calls, the two-way props, and the functions a host implements.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{Map, Value as Json};

use super::builtins::{CallDef, CallKind, ParamDef, builtin_calls};
use super::validation::schema_default;
use super::value::{Obj, Value};

/// Components and calls by name (lang-core `ParamMap` with its `callDefs`).
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    components: Vec<(String, Vec<ParamDef>)>,
    index: HashMap<String, usize>,
    calls: HashMap<String, CallDef>,
}

impl Catalog {
    pub fn component(&self, name: &str) -> Option<&[ParamDef]> {
        self.index.get(name).map(|i| self.components[*i].1.as_slice())
    }

    pub fn has_component(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    /// Component names in the schema's `$defs` order.
    pub fn component_names(&self) -> Vec<String> {
        self.components.iter().map(|(n, _)| n.clone()).collect()
    }

    pub fn call(&self, name: &str) -> Option<&CallDef> {
        self.calls.get(name)
    }

    /// The catalog of a library JSON Schema (`library.toJSONSchema()`, the spec's `schema`).
    pub fn compile(schema: &Json) -> Catalog {
        let empty = Map::new();
        let defs_json = schema.get("$defs").and_then(Json::as_object).unwrap_or(&empty);
        let components: Option<HashSet<&str>> =
            schema.get("properties").and_then(Json::as_object).map(|p| p.keys().map(String::as_str).collect());
        let action_names: HashSet<&str> = ["ActionExpression", "OpenUrl", "ToAssistant"]
            .into_iter()
            .chain(schema.get("actions").and_then(Json::as_object).into_iter().flat_map(|a| a.keys().map(String::as_str)))
            .collect();
        let mut data: HashMap<String, &Json> = HashMap::new();
        for (name, body) in defs_json {
            if is_zod_hoisted(name) {
                continue;
            }
            let is_data = match &components {
                Some(c) => !c.contains(name.as_str()),
                None => action_names.contains(name.as_str()),
            };
            if is_data {
                data.insert(format!("#/$defs/{name}"), body);
            }
        }
        let mut cat = Catalog::default();
        for (name, def) in defs_json {
            let is_component = match &components {
                Some(c) => c.contains(name.as_str()),
                None => !data.contains_key(&format!("#/$defs/{name}")),
            };
            if !is_component {
                continue;
            }
            cat.index.insert(name.clone(), cat.components.len());
            cat.components.push((name.clone(), compile_params(def, &data)));
        }
        cat.calls = builtin_calls().into_iter().collect();
        for (key, kind) in [("functions", CallKind::Function), ("actions", CallKind::Action)] {
            for (name, f) in schema.get(key).and_then(Json::as_object).into_iter().flatten() {
                let params = f.get("params").map(|p| compile_params(p, &data)).unwrap_or_default();
                cat.calls.insert(name.clone(), CallDef { kind, params, builtin: false, lazy: false });
            }
        }
        cat
    }
}

/// zod's name for an untagged recursive type (`__schema0`).
fn is_zod_hoisted(name: &str) -> bool {
    name.strip_prefix("__schema").is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn compile_params(def: &Json, data: &HashMap<String, &Json>) -> Vec<ParamDef> {
    let empty = Map::new();
    let properties = def.get("properties").and_then(Json::as_object).unwrap_or(&empty);
    let required: Vec<&str> =
        def.get("required").and_then(Json::as_array).map(|r| r.iter().filter_map(Json::as_str).collect()).unwrap_or_default();
    properties
        .iter()
        .map(|(key, schema)| {
            let schema = if data.is_empty() { schema.clone() } else { inline_data_refs(schema, data, &mut Vec::new()) };
            ParamDef {
                name: key.clone(),
                required: required.contains(&key.as_str()),
                default: schema_default(Some(&schema)).cloned(),
                schema: Some(schema),
            }
        })
        .collect()
}

/// `{$ref: "#/$defs/ActionExpression"}` → its body plus the keys beside the `$ref`, so data shapes validate inline.
/// A type that refers to itself stays a `$ref` inside its own body.
fn inline_data_refs(node: &Json, data: &HashMap<String, &Json>, inlining: &mut Vec<String>) -> Json {
    match node {
        Json::Object(map) => {
            if let Some(Json::String(r)) = map.get("$ref") {
                let Some(body) = data.get(r).filter(|_| !inlining.contains(r)) else { return node.clone() };
                inlining.push(r.clone());
                let body = inline_data_refs(body, data, inlining);
                inlining.pop();
                let mut out = body.as_object().cloned().unwrap_or_default();
                for (k, v) in map {
                    if k != "$ref" {
                        out.insert(k.clone(), v.clone());
                    }
                }
                return Json::Object(out);
            }
            Json::Object(map.iter().map(|(k, v)| (k.clone(), inline_data_refs(v, data, inlining))).collect())
        }
        Json::Array(items) => Json::Array(items.iter().map(|v| inline_data_refs(v, data, inlining)).collect()),
        other => other.clone(),
    }
}

/// A library function's implementation: its args by param name, a value or an error (`@Name threw: ...`).
pub type FunctionImpl = Rc<dyn Fn(&Obj) -> Result<Value, String>>;

/// A library function as the evaluator runs it: its schema entry and the host's implementation.
#[derive(Clone)]
pub struct RuntimeFunction {
    /// `params`: JSON Schema object of the args.
    pub params: Json,
    /// JSON Schema of the result, checked after each call.
    pub returns: Option<Json>,
    pub imp: FunctionImpl,
}

/// What a renderer needs of one component: its two-way props, its action props, whether it takes `rules`.
#[derive(Clone, Debug, Default)]
pub struct ComponentInfo {
    /// Props whose signature prints `$binding<…>`, in positional order.
    pub bound: Vec<String>,
    /// Props whose schema is the library's `ActionExpression`.
    pub actions: Vec<String>,
    /// The component takes validation `rules`.
    pub rules: bool,
}

/// One component library: what the parser reads and what the runtime calls.
#[derive(Clone)]
pub struct Library {
    spec: Rc<Json>,
    catalog: Rc<Catalog>,
    root: Option<String>,
    components: Vec<String>,
    info: Rc<HashMap<String, ComponentInfo>>,
    functions: HashMap<String, RuntimeFunction>,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library").field("root", &self.root).field("components", &self.components.len()).finish()
    }
}

impl Library {
    /// A library from its spec JSON: `{root, components: {Name: {signature, description}}, schema}`. Positional
    /// order is each component's `properties` key order in `schema.$defs`; two-way props are those whose signature
    /// prints `$binding<…>`.
    pub fn from_spec(spec: Json) -> Library {
        let schema = spec.get("schema").cloned().unwrap_or(Json::Null);
        let catalog = Catalog::compile(&schema);
        let root = spec.get("root").and_then(Json::as_str).map(str::to_owned);
        let entries = spec.get("components").and_then(Json::as_object);
        let components = entries.map(|c| c.keys().cloned().collect()).unwrap_or_default();
        let mut info = HashMap::new();
        for (name, entry) in entries.into_iter().flatten() {
            let signature = entry.get("signature").and_then(Json::as_str).unwrap_or_default();
            let bindable = binding_props(signature);
            let params = catalog.component(name).unwrap_or(&[]);
            let props = schema.get("$defs").and_then(|d| d.get(name)).and_then(|d| d.get("properties"));
            info.insert(
                name.clone(),
                ComponentInfo {
                    bound: params.iter().filter(|p| bindable.contains(&p.name)).map(|p| p.name.clone()).collect(),
                    actions: props
                        .and_then(Json::as_object)
                        .into_iter()
                        .flatten()
                        .filter(|(_, s)| s.get("$ref").and_then(Json::as_str) == Some("#/$defs/ActionExpression"))
                        .map(|(k, _)| k.clone())
                        .collect(),
                    rules: params.iter().any(|p| p.name == "rules"),
                },
            );
        }
        Library {
            spec: Rc::new(spec),
            catalog: Rc::new(catalog),
            root,
            components,
            info: Rc::new(info),
            functions: HashMap::new(),
        }
    }

    /// Parses `text` as the spec JSON.
    pub fn from_spec_str(text: &str) -> Result<Library, serde_json::Error> {
        Ok(Library::from_spec(serde_json::from_str(text)?))
    }

    /// Registers the implementation of a function the spec declares (`schema.functions`); undeclared names are
    /// ignored, as lang-core ignores them.
    pub fn with_function(mut self, name: &str, imp: impl Fn(&Obj) -> Result<Value, String> + 'static) -> Library {
        if let Some(def) = self.schema().get("functions").and_then(|f| f.get(name)) {
            let params = def.get("params").cloned().unwrap_or(Json::Null);
            let returns = def.get("returns").cloned();
            self.functions.insert(name.to_owned(), RuntimeFunction { params, returns, imp: Rc::new(imp) });
        }
        self
    }

    /// The spec as given.
    pub fn spec(&self) -> &Json {
        &self.spec
    }

    /// The library JSON Schema (`spec.schema`).
    pub fn schema(&self) -> &Json {
        self.spec.get("schema").unwrap_or(&Json::Null)
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The root component a program starts with (`root = Column([...])`).
    pub fn root(&self) -> Option<&str> {
        self.root.as_deref()
    }

    /// Component names in the spec's order.
    pub fn component_names(&self) -> &[String] {
        &self.components
    }

    /// `prop` of `component` is two-way (its signature prints `$binding<…>`).
    pub fn is_bindable(&self, component: &str, prop: &str) -> bool {
        self.info.get(component).is_some_and(|info| info.bound.iter().any(|b| b == prop))
    }

    /// A component's two-way props, action props and validation rules.
    pub fn component_info(&self, component: &str) -> Option<&ComponentInfo> {
        self.info.get(component)
    }

    /// The library functions with an implementation.
    pub fn functions(&self) -> &HashMap<String, RuntimeFunction> {
        &self.functions
    }

    /// The custom actions (`schema.actions`).
    pub fn actions(&self) -> Option<&Map<String, Json>> {
        self.schema().get("actions").and_then(Json::as_object)
    }

    /// Params of each custom action, in key order.
    pub fn action_params(&self, name: &str) -> Option<Vec<String>> {
        let params = self.actions()?.get(name)?.get("params")?.get("properties")?.as_object()?;
        Some(params.keys().cloned().collect())
    }
}

/// `value?: $binding<string>` → `value` (the reference runners' `/(\w+)\??: \$binding</g`).
fn binding_props(signature: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut rest = signature;
    while let Some(at) = rest.find(": $binding<") {
        let head = rest[..at].strip_suffix('?').unwrap_or(&rest[..at]);
        let name: String =
            head.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<Vec<_>>().into_iter().rev().collect();
        if !name.is_empty() {
            out.insert(name);
        }
        rest = &rest[at + 1..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_name_their_bindable_props() {
        let props = binding_props("Input(name: string, placeholder?: string, value?: $binding<string>, rules?: {})");
        assert_eq!(props, HashSet::from(["value".to_owned()]));
    }
}
