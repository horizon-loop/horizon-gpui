//! Catalogs: the components and functions a surface may use, loaded from A2UI 1.0 `catalog.json` documents. The
//! renderer reads what it needs for routing and validation: each component's properties, which of them reference
//! other components (`ComponentId`, `Child`, `ChildList`), its composition constraints, and each function's
//! callers, activation policy and return type.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use serde_json::Value;

use crate::error::{A2uiError, Result};

pub const BASIC_CATALOG_ID: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
pub const HORIZON_CATALOG_ID: &str = "https://horizonui.dev/a2ui/v1/catalog.json";
pub const PROTOCOL_VERSION: &str = "1.0";

/// The A2UI 1.0 Basic Catalog, vendored from the A2UI project (Apache-2.0).
pub const BASIC_CATALOG_JSON: &str = include_str!("../catalogs/basic_catalog.json");
/// The shared types every 1.0 catalog references (`common_types.json`), vendored from the A2UI project.
pub const COMMON_TYPES_JSON: &str = include_str!("../catalogs/common_types.json");
/// The HorizonUI catalog (`horizon-ui/a2ui/catalog.json`, generated from the web components): the 18 basic
/// components drawn with HorizonUI plus the HorizonUI agent-facing components.
pub const HORIZON_CATALOG_JSON: &str = include_str!("../catalogs/horizon_catalog.json");

/// Who may call a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllowedCallers {
    RendererOnly,
    AgentOnly,
    RendererOrAgent,
}

impl AllowedCallers {
    pub fn renderer_may_call(self) -> bool {
        self != AllowedCallers::AgentOnly
    }

    pub fn agent_may_call(self) -> bool {
        self != AllowedCallers::RendererOnly
    }
}

#[derive(Clone, Debug)]
pub struct FunctionDef {
    pub name: String,
    /// `string`, `number`, `boolean`, `array`, `object`, `validationResult`, `any` or `void`.
    pub return_type: String,
    pub allowed_callers: AllowedCallers,
    pub requires_user_activation: bool,
    /// The JSON Schema of `args`, when declared.
    pub args: Option<Value>,
}

/// How a property references other components.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    /// One component id (`ComponentId`, `Child`).
    Single,
    /// A `ChildList`: an array of ids, or a template `{componentId, path}`.
    List,
}

/// One step from a component object to a reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefStep {
    Key(String),
    /// Every item of an array.
    Each,
}

/// Where a component holds references: `children` (list), `child` (single), `tabs[*].child` (single).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefPath {
    pub steps: Vec<RefStep>,
    pub kind: RefKind,
}

#[derive(Clone, Debug)]
pub struct ComponentDef {
    pub name: String,
    pub description: Option<String>,
    /// Properties, merged across `allOf` branches.
    pub properties: BTreeMap<String, Value>,
    pub required: Vec<String>,
    pub refs: Vec<RefPath>,
    /// Properties typed `DynamicString`, `DynamicNumber`, ... : resolved values are coerced to that type.
    pub dynamic: BTreeMap<String, DynKind>,
    /// Properties typed `Action`: kept as written and run when the user triggers them.
    pub actions: Vec<String>,
    /// Whether the component takes `@checks` (it composes `Checkable`).
    pub checkable: bool,
    pub allowed_parents: Option<Vec<String>>,
    pub allowed_children: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub id: String,
    pub protocol_version: String,
    pub instructions: Option<String>,
    pub components: BTreeMap<String, ComponentDef>,
    pub functions: BTreeMap<String, FunctionDef>,
    /// The catalog's `$defs` (leaf definitions such as `Weight`).
    pub defs: Value,
    /// The document it was loaded from.
    pub document: Value,
}

impl Catalog {
    /// The Basic Catalog (parsed once).
    pub fn basic() -> Arc<Catalog> {
        static BASIC: LazyLock<Arc<Catalog>> = LazyLock::new(|| {
            let document = serde_json::from_str(BASIC_CATALOG_JSON).expect("vendored basic catalog is JSON");
            Arc::new(Catalog::from_json(&document).expect("vendored basic catalog loads"))
        });
        BASIC.clone()
    }

    /// The HorizonUI catalog (parsed once).
    pub fn horizon() -> Arc<Catalog> {
        static HORIZON: LazyLock<Arc<Catalog>> = LazyLock::new(|| {
            let document = serde_json::from_str(HORIZON_CATALOG_JSON).expect("vendored HorizonUI catalog is JSON");
            Arc::new(Catalog::from_json(&document).expect("vendored HorizonUI catalog loads"))
        });
        HORIZON.clone()
    }

    /// Loads an A2UI catalog document. `catalogId` (or `$id`) is required; `protocolVersion` defaults to `0.9` as
    /// the specification says.
    pub fn from_json(document: &Value) -> Result<Catalog> {
        let object = document.as_object().ok_or_else(|| A2uiError::catalog("A catalog must be a JSON object"))?;
        let id = object
            .get("catalogId")
            .or_else(|| object.get("$id"))
            .and_then(Value::as_str)
            .ok_or_else(|| A2uiError::catalog("A catalog needs a string catalogId"))?
            .to_owned();
        let protocol_version = object.get("protocolVersion").and_then(Value::as_str).unwrap_or("0.9").to_owned();
        let defs = object.get("$defs").cloned().unwrap_or(Value::Null);
        let mut catalog = Catalog {
            id,
            protocol_version,
            instructions: object.get("instructions").and_then(Value::as_str).map(str::to_owned),
            components: BTreeMap::new(),
            functions: BTreeMap::new(),
            defs,
            document: document.clone(),
        };
        if let Some(components) = object.get("components").and_then(Value::as_object) {
            for (name, schema) in components {
                let def = catalog.component_def(name, schema);
                catalog.components.insert(name.clone(), def);
            }
        }
        if let Some(functions) = object.get("functions").and_then(Value::as_object) {
            for (name, schema) in functions {
                catalog.functions.insert(name.clone(), function_def(name, schema)?);
            }
        }
        Ok(catalog)
    }

    /// A catalog with only an id and version (capability stubs, tests).
    pub fn stub(id: impl Into<String>, protocol_version: impl Into<String>) -> Catalog {
        Catalog {
            id: id.into(),
            protocol_version: protocol_version.into(),
            instructions: None,
            components: BTreeMap::new(),
            functions: BTreeMap::new(),
            defs: Value::Null,
            document: Value::Null,
        }
    }

    /// The same catalog under another id (fixtures that alias the basic catalog as `"basic"`).
    pub fn with_id(&self, id: impl Into<String>) -> Catalog {
        Catalog { id: id.into(), ..self.clone() }
    }

    pub fn component(&self, name: &str) -> Option<&ComponentDef> {
        self.components.get(name)
    }

    pub fn function(&self, name: &str) -> Option<&FunctionDef> {
        self.functions.get(name)
    }

    fn component_def(&self, name: &str, schema: &Value) -> ComponentDef {
        let mut def = ComponentDef {
            name: name.to_owned(),
            description: schema.get("description").and_then(Value::as_str).map(str::to_owned),
            properties: BTreeMap::new(),
            required: Vec::new(),
            refs: Vec::new(),
            checkable: false,
            dynamic: BTreeMap::new(),
            actions: Vec::new(),
            allowed_parents: string_list(schema.get("allowedParents")),
            allowed_children: string_list(schema.get("allowedChildren")),
        };
        self.merge_object(schema, &mut def, 0);
        let mut refs = Vec::new();
        for (key, property) in &def.properties {
            self.collect_refs(property, vec![RefStep::Key(key.clone())], &mut refs, 0);
        }
        def.refs = refs;
        for (key, property) in &def.properties {
            match self.common_type(property) {
                Some("DynamicString") => def.dynamic.insert(key.clone(), DynKind::String),
                Some("DynamicNumber") => def.dynamic.insert(key.clone(), DynKind::Number),
                Some("DynamicBoolean") => def.dynamic.insert(key.clone(), DynKind::Boolean),
                Some("DynamicStringList") => def.dynamic.insert(key.clone(), DynKind::StringList),
                Some("Action") => {
                    def.actions.push(key.clone());
                    None
                }
                _ => None,
            };
        }
        def
    }

    /// Merges `properties` and `required` of an object schema and its `allOf` branches into `def`.
    fn merge_object(&self, schema: &Value, def: &mut ComponentDef, depth: usize) {
        if depth > 8 {
            return;
        }
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            if common_type_name(reference) == Some("Checkable") {
                def.checkable = true;
            }
            if let Some(target) = self.resolve_local(reference) {
                self.merge_object(target, def, depth + 1);
            }
        }
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (key, property) in properties {
                if key == "@checks" {
                    def.checkable = true;
                }
                def.properties.insert(key.clone(), property.clone());
            }
        }
        for required in string_list(schema.get("required")).unwrap_or_default() {
            if !def.required.contains(&required) {
                def.required.push(required);
            }
        }
        for branch in schema.get("allOf").and_then(Value::as_array).into_iter().flatten() {
            self.merge_object(branch, def, depth + 1);
        }
    }

    fn collect_refs(&self, schema: &Value, steps: Vec<RefStep>, out: &mut Vec<RefPath>, depth: usize) {
        if depth > 8 {
            return;
        }
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            match common_type_name(reference) {
                Some("ComponentId" | "Child") => return out.push(RefPath { steps, kind: RefKind::Single }),
                Some("ChildList") => return out.push(RefPath { steps, kind: RefKind::List }),
                _ => {}
            }
            if let Some(target) = self.resolve_local(reference) {
                self.collect_refs(target, steps.clone(), out, depth + 1);
            }
        }
        if let Some(items) = schema.get("items") {
            let mut item_steps = steps.clone();
            item_steps.push(RefStep::Each);
            self.collect_refs(items, item_steps, out, depth + 1);
        }
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (key, property) in properties {
                let mut property_steps = steps.clone();
                property_steps.push(RefStep::Key(key.clone()));
                self.collect_refs(property, property_steps, out, depth + 1);
            }
        }
        for combiner in ["allOf", "anyOf", "oneOf"] {
            for branch in schema.get(combiner).and_then(Value::as_array).into_iter().flatten() {
                self.collect_refs(branch, steps.clone(), out, depth + 1);
            }
        }
        out.dedup();
    }

    /// `#/$defs/Name` within this catalog.
    fn resolve_local(&self, reference: &str) -> Option<&Value> {
        let name = reference.strip_prefix("#/$defs/")?;
        self.defs.get(name)
    }

    /// The `common_types.json` definition a property schema stands for, through local `$ref`s and `allOf`.
    fn common_type<'s>(&'s self, schema: &'s Value) -> Option<&'s str> {
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            return common_type_name(reference).or_else(|| self.common_type(self.resolve_local(reference)?));
        }
        schema.get("allOf")?.as_array()?.iter().find_map(|branch| self.common_type(branch))
    }
}

/// How a resolved dynamic property is coerced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynKind {
    String,
    Number,
    Boolean,
    StringList,
}

/// `common_types.json#/$defs/Child` → `Child`. A local `#/$defs/<Name>` with a common type's name counts too
/// (hand-written catalogs often reference `#/$defs/ChildList`).
fn common_type_name(reference: &str) -> Option<&str> {
    const COMMON: [&str; 14] = [
        "ComponentId",
        "Child",
        "ChildList",
        "DynamicString",
        "DynamicNumber",
        "DynamicBoolean",
        "DynamicStringList",
        "DynamicValue",
        "AccessibilityAttributes",
        "CheckRule",
        "Checkable",
        "Action",
        "DataBinding",
        "FunctionCall",
    ];
    reference
        .strip_prefix("common_types.json#/$defs/")
        .or_else(|| reference.strip_prefix("#/$defs/").filter(|name| COMMON.contains(name)))
}

fn string_list(value: Option<&Value>) -> Option<Vec<String>> {
    Some(value?.as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

fn function_def(name: &str, schema: &Value) -> Result<FunctionDef> {
    let allowed_callers = match schema.get("allowedCallers").and_then(Value::as_str) {
        None | Some("rendererOnly") => AllowedCallers::RendererOnly,
        Some("agentOnly") => AllowedCallers::AgentOnly,
        Some("rendererOrAgent") => AllowedCallers::RendererOrAgent,
        Some(other) => {
            return Err(A2uiError::catalog(format!("Function '{name}' has unknown allowedCallers '{other}'")));
        }
    };
    Ok(FunctionDef {
        name: name.to_owned(),
        return_type: schema.get("returnType").and_then(Value::as_str).unwrap_or("any").to_owned(),
        allowed_callers,
        requires_user_activation: schema.get("requiresUserActivation").and_then(Value::as_bool).unwrap_or(false),
        args: schema.pointer("/properties/args").cloned(),
    })
}

/// UAX #31 identifier: `^[\p{XID_Start}_][\p{XID_Continue}]*$`.
pub fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first == '_' || unicode_ident::is_xid_start(first))
        && chars.all(unicode_ident::is_xid_continue)
}

/// Every id `component` references. Template children report their `componentId`.
pub fn component_refs<'a>(def: &ComponentDef, component: &'a Value) -> Vec<&'a str> {
    let mut ids = Vec::new();
    for value in reference_values(def, component) {
        match value {
            Value::String(id) => ids.push(id.as_str()),
            Value::Array(list) => ids.extend(list.iter().filter_map(Value::as_str)),
            Value::Object(template) => ids.extend(template.get("componentId").and_then(Value::as_str)),
            _ => {}
        }
    }
    ids
}

/// The reference values `component` holds, as written: ids, id arrays and template objects, in schema order.
pub fn reference_values<'a>(def: &ComponentDef, component: &'a Value) -> Vec<&'a Value> {
    let mut out = Vec::new();
    for path in &def.refs {
        collect_ref_values(component, &path.steps, path.kind, &mut out);
    }
    out
}

fn collect_ref_values<'a>(value: &'a Value, steps: &[RefStep], kind: RefKind, out: &mut Vec<&'a Value>) {
    let Some((step, rest)) = steps.split_first() else {
        match (kind, value) {
            (RefKind::Single, Value::String(_)) | (RefKind::List, Value::Array(_) | Value::Object(_)) => {
                out.push(value)
            }
            _ => {}
        }
        return;
    };
    match step {
        RefStep::Key(key) => {
            if let Some(child) = value.get(key.as_str()) {
                collect_ref_values(child, rest, kind, out);
            }
        }
        RefStep::Each => {
            for item in value.as_array().into_iter().flatten() {
                collect_ref_values(item, rest, kind, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_catalog_has_eighteen_components_and_their_refs() {
        let basic = Catalog::basic();
        assert_eq!(basic.id, BASIC_CATALOG_ID);
        assert_eq!(basic.components.len(), 18);
        let tabs = basic.component("Tabs").unwrap();
        assert_eq!(tabs.refs[0].steps, [RefStep::Key("tabs".into()), RefStep::Each, RefStep::Key("child".into())]);
        assert!(basic.component("Button").unwrap().checkable);
        assert!(basic.component("Button").unwrap().required.contains(&"action".to_owned()));
        assert!(basic.function("openUrl").unwrap().requires_user_activation);
        assert!(is_identifier("user_card") && is_identifier("größe") && !is_identifier("user-card"));
    }
}
