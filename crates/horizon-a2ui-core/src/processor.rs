//! The message processor: applies agent → renderer messages to surfaces (create, update components, update data,
//! delete), answers `callRendererFunction`, settles `agentFunctionResponse`, validates what arrives, and queues every
//! renderer → agent message (actions, agent function calls, function responses, errors) in an outbox the host drains.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::catalog::{
    BASIC_CATALOG_ID, Catalog, ComponentDef, DynKind, PROTOCOL_VERSION, component_refs, is_identifier, reference_values,
};
use crate::data_model::DataModel;
use crate::error::{A2uiError, ErrorKind, Result, code};
use crate::eval::{AgentCalls, CatalogSet, Effect, Env, Mode, Scope};
use crate::expression::{Expr, parse_template};
use crate::functions::Functions;
use crate::message::{
    ActionEvent, AgentMessage, CallRendererFunction, CreateSurface, FunctionError, RendererMessage, check_metadata,
};
use crate::resolve::{Resolved, expand_children, resolve_component};

/// The deepest JSON nesting a component may carry.
pub const MAX_VALUE_DEPTH: usize = 50;

/// Which completeness rules a processor enforces. [`ValidationConfig::STRICT`] is the validator's view (every
/// `updateComponents` must leave a complete tree); [`ValidationConfig::RELAXED`] is progressive rendering, where
/// components may arrive before their parents and references may dangle until they are filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationConfig {
    pub allow_orphan_components: bool,
    pub allow_dangling_references: bool,
    pub allow_missing_root: bool,
    /// Components, properties and functions the resolved catalog does not declare. Undeclared functions are then
    /// routed to the agent.
    pub allow_unknown_elements: bool,
    /// Deepest component nesting from the root.
    pub max_depth: usize,
}

impl ValidationConfig {
    pub const STRICT: ValidationConfig = ValidationConfig {
        allow_orphan_components: false,
        allow_dangling_references: false,
        allow_missing_root: false,
        allow_unknown_elements: false,
        max_depth: 64,
    };
    pub const RELAXED: ValidationConfig = ValidationConfig {
        allow_orphan_components: true,
        allow_dangling_references: true,
        allow_missing_root: true,
        allow_unknown_elements: true,
        max_depth: 64,
    };
}

impl Default for ValidationConfig {
    fn default() -> Self {
        ValidationConfig::RELAXED
    }
}

/// One surface: its components (as sent, by id, in arrival order), data model and settings.
pub struct Surface {
    pub id: String,
    pub catalog_id: Option<String>,
    pub send_data_model: bool,
    pub metadata: Option<Value>,
    pub components: Map<String, Value>,
    pub data: DataModel,
    pub agent: AgentCalls,
    /// Bumped on every change, so views know when to redraw.
    pub version: u64,
    /// Evaluation errors already reported to the agent since the last change.
    reported: RefCell<HashSet<String>>,
}

impl Surface {
    pub fn component(&self, id: &str) -> Option<&Map<String, Value>> {
        self.components.get(id).and_then(Value::as_object)
    }

    pub fn has_root(&self) -> bool {
        self.components.contains_key("root")
    }
}

/// Applies messages; see the module docs.
pub struct MessageProcessor {
    catalogs: CatalogSet,
    functions: Functions,
    surfaces: Vec<Surface>,
    config: ValidationConfig,
    outbox: RefCell<Vec<RendererMessage>>,
    effects: RefCell<Vec<Effect>>,
}

impl Default for MessageProcessor {
    /// The Basic Catalog, relaxed validation.
    fn default() -> Self {
        MessageProcessor::new([Catalog::basic()])
    }
}

impl MessageProcessor {
    pub fn new(catalogs: impl IntoIterator<Item = Arc<Catalog>>) -> Self {
        MessageProcessor {
            catalogs: catalogs.into_iter().map(|catalog| (catalog.id.clone(), catalog)).collect(),
            functions: Functions::default(),
            surfaces: Vec::new(),
            config: ValidationConfig::default(),
            outbox: RefCell::new(Vec::new()),
            effects: RefCell::new(Vec::new()),
        }
    }

    pub fn with_validation(mut self, config: ValidationConfig) -> Self {
        self.config = config;
        self
    }

    pub fn validation(&self) -> ValidationConfig {
        self.config
    }

    pub fn set_validation(&mut self, config: ValidationConfig) {
        self.config = config;
    }

    /// Registers a catalog. A different catalog under an id already in use is a catalog error.
    pub fn add_catalog(&mut self, catalog: Arc<Catalog>) -> Result<()> {
        if let Some(existing) = self.catalogs.get(&catalog.id)
            && existing.document != catalog.document
        {
            return Err(A2uiError::catalog(format!("A different catalog is already registered as '{}'", catalog.id)));
        }
        self.catalogs.insert(catalog.id.clone(), catalog);
        Ok(())
    }

    pub fn catalogs(&self) -> &CatalogSet {
        &self.catalogs
    }

    /// The renderer functions; register host capabilities here.
    pub fn functions_mut(&mut self) -> &mut Functions {
        &mut self.functions
    }

    pub fn functions(&self) -> &Functions {
        &self.functions
    }

    pub fn surfaces(&self) -> impl Iterator<Item = &Surface> {
        self.surfaces.iter()
    }

    pub fn surface(&self, id: &str) -> Option<&Surface> {
        self.surfaces.iter().find(|surface| surface.id == id)
    }

    fn surface_mut(&mut self, id: &str) -> Option<&mut Surface> {
        self.surfaces.iter_mut().find(|surface| surface.id == id)
    }

    /// Takes the queued renderer → agent messages.
    pub fn drain_outbox(&self) -> Vec<RendererMessage> {
        std::mem::take(&mut self.outbox.borrow_mut())
    }

    /// Takes the queued effects (URLs to open).
    pub fn drain_effects(&self) -> Vec<Effect> {
        std::mem::take(&mut self.effects.borrow_mut())
    }

    /// Whether outbound messages or effects are waiting.
    pub fn has_outbound(&self) -> bool {
        !self.outbox.borrow().is_empty() || !self.effects.borrow().is_empty()
    }

    /// `a2uiRendererCapabilities` for transport metadata.
    pub fn capabilities(&self, include_inline_catalogs: bool) -> Value {
        let ids: Vec<&String> = self
            .catalogs
            .values()
            .filter(|catalog| catalog.protocol_version == PROTOCOL_VERSION)
            .map(|c| &c.id)
            .collect();
        let mut capabilities = json!({ "supportedCatalogIds": ids });
        if include_inline_catalogs {
            let inline: Vec<Value> = self
                .catalogs
                .values()
                .filter(|catalog| catalog.protocol_version == PROTOCOL_VERSION && !catalog.document.is_null())
                .map(|catalog| catalog.document.clone())
                .collect();
            capabilities["inlineCatalogs"] = Value::Array(inline);
        }
        json!({ PROTOCOL_VERSION: capabilities })
    }

    /// `a2uiRendererDataModel`: the data models of the surfaces that asked for `sendDataModel`.
    pub fn data_model_metadata(&self) -> Value {
        let surfaces: Map<String, Value> = self
            .surfaces
            .iter()
            .filter(|surface| surface.send_data_model)
            .map(|surface| (surface.id.clone(), surface.data.root().clone()))
            .collect();
        json!({ "version": PROTOCOL_VERSION, "surfaces": surfaces })
    }

    /// Parses and applies text: one JSON envelope, a JSON array of envelopes, `{"messages": [...]}`, or JSON Lines.
    /// Every failure is also queued as an `error` message. Lines after a failing line still apply.
    pub fn process_str(&mut self, text: &str) -> Vec<A2uiError> {
        if let Ok(value) = serde_json::from_str::<Value>(text) {
            return self.process(&value).err().into_iter().collect();
        }
        let mut errors = Vec::new();
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            let outcome = serde_json::from_str::<Value>(line)
                .map_err(|error| self.report(A2uiError::parse(format!("Invalid JSON: {error}"))))
                .and_then(|value| self.process(&value));
            if let Err(error) = outcome {
                errors.push(error);
            }
        }
        errors
    }

    /// Applies one envelope, an array of envelopes or a `{"messages": [...]}` wrapper. Stops at the first failure,
    /// which is returned and queued as an `error` message; the failing message changes nothing.
    pub fn process(&mut self, input: &Value) -> Result<()> {
        if let Some(messages) = input.as_array().or_else(|| input.get("messages").and_then(Value::as_array)) {
            return messages.iter().try_for_each(|message| self.process(message));
        }
        let message = AgentMessage::from_json(input).map_err(|error| self.report(error))?;
        let surface_id = message.surface_id().map(str::to_owned);
        self.apply(message).map_err(|error| {
            let error = match (&surface_id, error.function_call_id.is_none()) {
                (Some(surface_id), true) => error.with_surface(surface_id),
                _ => error,
            };
            self.report(error)
        })
    }

    fn report(&self, error: A2uiError) -> A2uiError {
        self.outbox.borrow_mut().push(RendererMessage::Error(error.clone()));
        error
    }

    fn apply(&mut self, message: AgentMessage) -> Result<()> {
        match message {
            AgentMessage::CreateSurface(create) => self.create_surface(create),
            AgentMessage::UpdateComponents { surface_id, components } => {
                let surface = self.surface(&surface_id).ok_or_else(|| not_found(&surface_id))?;
                let candidate = self.candidate(surface, &components, "/components")?;
                let surface = self.surface_mut(&surface_id).expect("checked");
                surface.components = candidate;
                touch(surface);
                Ok(())
            }
            AgentMessage::UpdateDataModel { surface_id, path, value } => {
                let surface = self.surface_mut(&surface_id).ok_or_else(|| not_found(&surface_id))?;
                if value.is_null() {
                    surface.data.delete(&path)?
                } else {
                    surface.data.set(&path, value)?
                };
                touch(surface);
                Ok(())
            }
            AgentMessage::DeleteSurface { surface_id } => {
                if let Some(index) = self.surfaces.iter().position(|surface| surface.id == surface_id) {
                    self.surfaces.remove(index).agent.cancel();
                }
                Ok(())
            }
            AgentMessage::CallRendererFunction(call) => {
                let function_call_id = call.function_call_id.clone();
                let outcome = self.call_renderer_function(&call);
                self.outbox.borrow_mut().push(RendererMessage::RendererFunctionResponse { function_call_id, outcome });
                Ok(())
            }
            AgentMessage::AgentFunctionResponse(response) => {
                let error = response.outcome.as_ref().err().cloned();
                let Some(surface) = self.surfaces.iter_mut().find(|s| s.agent.is_pending(&response.function_call_id))
                else {
                    return Ok(());
                };
                surface.agent.settle(&response.function_call_id, response.outcome);
                touch(surface);
                if let Some(error) = error {
                    let message = format!("Agent function failed: {} ({})", error.message, error.code);
                    self.report(A2uiError::expression(message).with_call(response.function_call_id));
                }
                Ok(())
            }
        }
    }

    fn create_surface(&mut self, create: CreateSurface) -> Result<()> {
        if self.surface(&create.surface_id).is_some() {
            return Err(A2uiError::integrity(format!("Surface '{}' already exists", create.surface_id)));
        }
        if let Some(catalog_id) = &create.catalog_id {
            self.env_catalog(Some(catalog_id), None, "Surface")?;
        }
        let mut surface = Surface {
            id: create.surface_id.clone(),
            catalog_id: create.catalog_id,
            send_data_model: create.send_data_model,
            metadata: create.metadata,
            components: Map::new(),
            data: DataModel::new(create.data_model.unwrap_or_else(|| Value::Object(Map::new()))),
            agent: AgentCalls::default(),
            version: 1,
            reported: RefCell::new(HashSet::new()),
        };
        if !create.components.is_empty() {
            surface.components = self.candidate(&surface, &create.components, "/components")?;
        }
        self.surfaces.push(surface);
        Ok(())
    }

    fn env_catalog<'s>(
        &'s self,
        explicit: Option<&str>,
        default: Option<&str>,
        what: &str,
    ) -> Result<&'s Arc<Catalog>> {
        let functions = &self.functions;
        let data = Value::Null;
        let env = Env::detached(&data, &self.catalogs, functions, default);
        env.catalog(explicit, what).map(|catalog| self.catalogs.get(&catalog.id).expect("found"))
    }

    /// `surface`'s components with `components` merged in, checked component by component and then as a tree.
    fn candidate(&self, surface: &Surface, components: &[Value], at: &str) -> Result<Map<String, Value>> {
        let mut seen = HashMap::new();
        let mut merged = surface.components.clone();
        for (index, component) in components.iter().enumerate() {
            let path = format!("{at}/{index}");
            let component = self.normalize_envelope(surface, component);
            let id = self.check_component(surface, &component, &path)?;
            if seen.insert(id.clone(), index).is_some() {
                let error = A2uiError::integrity(format!("Duplicate component id '{id}' in one message"));
                return Err(error.with_path(format!("{path}/id")));
            }
            merged.insert(id, component);
        }
        self.check_tree(surface, &merged, &seen, at)?;
        Ok(merged)
    }

    /// Older agents write the envelope keys without the `@` sigil. `catalogId` and `metadata` count as `@catalogId`
    /// and `@metadata` when the component they would route to does not declare a property of that name.
    fn normalize_envelope(&self, surface: &Surface, component: &Value) -> Value {
        let Some(object) = component.as_object() else { return component.clone() };
        let mut object = object.clone();
        let name = object.get("component").and_then(Value::as_str).unwrap_or_default().to_owned();
        let declares = |catalog_id: Option<&str>, key: &str| {
            self.env_catalog(catalog_id, surface.catalog_id.as_deref(), "Component")
                .ok()
                .and_then(|catalog| catalog.component(&name))
                .is_some_and(|def| def.properties.contains_key(key))
        };
        if !object.contains_key("@catalogId")
            && let Some(Value::String(catalog_id)) = object.get("catalogId").cloned()
            && self.catalogs.contains_key(&catalog_id)
            && !declares(Some(&catalog_id), "catalogId")
        {
            object.shift_remove("catalogId");
            object.insert("@catalogId".into(), catalog_id.into());
        }
        let catalog_id = object.get("@catalogId").and_then(Value::as_str).map(str::to_owned);
        if !object.contains_key("@metadata")
            && object.get("metadata").is_some_and(|metadata| metadata.get("extensions").is_some())
            && !declares(catalog_id.as_deref(), "metadata")
        {
            let metadata = object.shift_remove("metadata").expect("present");
            object.insert("@metadata".into(), metadata);
        }
        Value::Object(object)
    }

    fn def_for<'s>(&'s self, surface: &Surface, component: &Map<String, Value>) -> Result<Option<&'s ComponentDef>> {
        let explicit = component.get("@catalogId").and_then(Value::as_str);
        let what = format!("Component '{}'", component.get("id").and_then(Value::as_str).unwrap_or_default());
        let catalog = self.env_catalog(explicit, surface.catalog_id.as_deref(), &what)?;
        let name = component.get("component").and_then(Value::as_str).unwrap_or_default();
        Ok(catalog.component(name))
    }

    /// Checks one component on its own; returns its id.
    fn check_component(&self, surface: &Surface, component: &Value, path: &str) -> Result<String> {
        let invalid = |at: &str, message: String| A2uiError::validation(message).with_path(format!("{path}{at}"));
        let object = component.as_object().ok_or_else(|| invalid("", "A component must be an object".into()))?;
        let id = match object.get("id") {
            Some(Value::String(id)) => id.clone(),
            _ => return Err(invalid("/id", "A component needs a string id".into())),
        };
        let strict = !self.config.allow_unknown_elements;
        if strict && !is_identifier(&id) {
            return Err(invalid("/id", format!("Component id '{id}' is not a valid UAX #31 identifier")));
        }
        let name = match object.get("component") {
            Some(Value::String(name)) => name.clone(),
            _ => return Err(invalid("/component", format!("Component '{id}' needs a string 'component' type"))),
        };
        if name == "Surface" {
            return Err(invalid("/component", "'Surface' is reserved for the surface container".into()));
        }
        if object.get("@catalogId").is_some_and(|catalog| !catalog.is_string()) {
            return Err(invalid("/@catalogId", format!("@catalogId of component '{id}' must be a string")));
        }
        if let Some(metadata) = object.get("@metadata") {
            let at = format!("@metadata of component '{id}'");
            check_metadata(metadata, &at).map_err(|error| error.with_path(format!("{path}/@metadata")))?;
        }
        if object.get("@accessibility").is_some_and(|a11y| !a11y.is_object()) {
            return Err(invalid("/@accessibility", format!("@accessibility of component '{id}' must be an object")));
        }
        let envelope = crate::resolve::ENVELOPE_KEYS;
        if let Some(key) = object.keys().find(|key| key.starts_with('@') && !envelope.contains(&key.as_str())) {
            return Err(invalid(&format!("/{key}"), format!("Unknown envelope key '{key}' on component '{id}'")));
        }
        if depth(component) > MAX_VALUE_DEPTH {
            let message =
                format!("Global recursion limit exceeded: component '{id}' nests deeper than {MAX_VALUE_DEPTH}");
            return Err(A2uiError::recursion(message).with_path(path).with_code(code::RECURSION_LIMIT_EXCEEDED));
        }
        let def = self.def_for(surface, object).map_err(|error| error.with_path(path))?;
        let catalog_id =
            object.get("@catalogId").and_then(Value::as_str).or(surface.catalog_id.as_deref()).unwrap_or_default();
        match def {
            None if strict => {
                return Err(invalid("/component", format!("Unknown component '{name}' in catalog '{catalog_id}'")));
            }
            None => {}
            Some(def) => {
                if strict
                    && let Some(missing) =
                        def.required.iter().find(|key| *key != "component" && !object.contains_key(*key))
                {
                    let message = format!("Component '{id}' ({name}) is missing required property '{missing}'");
                    return Err(invalid(&format!("/{missing}"), message));
                }
                for (key, value) in object {
                    if key.starts_with('@') || key == "id" || key == "component" {
                        continue;
                    }
                    let Some(schema) = def.properties.get(key) else {
                        if strict {
                            let message = format!("Unknown property '{key}' on component '{id}' ({name})");
                            return Err(invalid(&format!("/{key}"), message));
                        }
                        continue;
                    };
                    if strict && let Some(expected) = literal_mismatch(def, key, schema, value) {
                        let message = format!("Property '{key}' of component '{id}' ({name}) must be {expected}");
                        return Err(invalid(&format!("/{key}"), message));
                    }
                }
            }
        }
        for (key, value) in object {
            if key == "id" || key == "component" || key == "@catalogId" || key == "@metadata" {
                continue;
            }
            self.check_dynamic(surface, value, &format!("{path}/{key}"), None)?;
        }
        Ok(id)
    }

    /// Checks bindings and calls inside a property value: reserved keys, function names and catalogs.
    fn check_dynamic(&self, surface: &Surface, value: &Value, path: &str, inherited: Option<&str>) -> Result<()> {
        match value {
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    self.check_dynamic(surface, item, &format!("{path}/{index}"), inherited)?;
                }
                Ok(())
            }
            Value::Object(object) => {
                if let Some(binding) = object.get("@path") {
                    if !binding.is_string() || object.len() != 1 {
                        return Err(A2uiError::validation("A data binding is exactly {\"@path\": \"<pointer>\"}")
                            .with_path(path));
                    }
                    return Ok(());
                }
                if let Some(name) = object.get("@call") {
                    return self.check_call(surface, object, name, path, inherited);
                }
                for (key, value) in object {
                    if key.starts_with('@') && !key.starts_with("@@") {
                        return Err(A2uiError::validation(format!("Unknown directive '{key}'"))
                            .with_path(format!("{path}/{key}")));
                    }
                    self.check_dynamic(surface, value, &format!("{path}/{key}"), inherited)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn check_call(
        &self,
        surface: &Surface,
        call: &Map<String, Value>,
        name: &Value,
        path: &str,
        inherited: Option<&str>,
    ) -> Result<()> {
        let invalid = |message: String| A2uiError::validation(message).with_path(path);
        let name = name.as_str().ok_or_else(|| invalid("@call must be a string".into()))?;
        let args_path = format!("{path}/args");
        let args = match call.get("args") {
            None => None,
            Some(Value::Object(args)) => Some(args),
            Some(_) => return Err(invalid(format!("args of '{name}' must be an object"))),
        };
        if let Some(system) = name.strip_prefix('@') {
            if system != "index" {
                return Err(invalid(format!("Unknown system function '{name}'")));
            }
        } else {
            if !is_identifier(name) {
                return Err(invalid(format!("Function name '{name}' is not a valid UAX #31 identifier")));
            }
            let explicit = match call.get("catalogId") {
                None => None,
                Some(Value::String(id)) => Some(id.as_str()),
                Some(_) => return Err(invalid(format!("catalogId of call '{name}' must be a string"))),
            };
            let what = format!("Function call '{name}'");
            let catalog = self.env_catalog(explicit.or(inherited), surface.catalog_id.as_deref(), &what)?;
            match catalog.function(name) {
                None if !self.config.allow_unknown_elements => {
                    return Err(invalid(format!("Unrecognized function '{name}'")));
                }
                None => {}
                Some(def) => {
                    let declared =
                        def.args.as_ref().and_then(|schema| schema.get("properties")).and_then(Value::as_object);
                    for required in
                        def.args.iter().flat_map(|schema| schema.get("required").and_then(Value::as_array)).flatten()
                    {
                        let required = required.as_str().unwrap_or_default();
                        if !args.is_some_and(|args| args.contains_key(required)) {
                            return Err(A2uiError::validation(format!(
                                "Function '{name}' is missing argument '{required}'"
                            ))
                            .with_path(format!("{args_path}/{required}")));
                        }
                    }
                    if let (Some(declared), Some(args)) = (declared, args) {
                        for (key, value) in args {
                            let Some(schema) = declared.get(key) else { continue };
                            if !literal_matches(schema, value) {
                                return Err(A2uiError::validation(format!(
                                    "Argument '{key}' of '{name}' has the wrong type"
                                ))
                                .with_path(format!("{args_path}/{key}")));
                            }
                        }
                    }
                }
            }
            if name == "formatString"
                && let Some(Value::String(template)) = args.and_then(|args| args.get("value"))
            {
                let parts = parse_template(template)
                    .map_err(|error| A2uiError::validation(error.message).with_path(&args_path))?;
                for part in parts {
                    self.check_template_call(surface, &part, &catalog.id, &args_path)?;
                }
            }
        }
        for (key, value) in args.into_iter().flatten() {
            self.check_dynamic(surface, value, &format!("{args_path}/{key}"), None)?;
        }
        Ok(())
    }

    fn check_template_call(&self, surface: &Surface, expr: &Expr, catalog_id: &str, path: &str) -> Result<()> {
        let Expr::Call { name, args } = expr else { return Ok(()) };
        if !name.starts_with('@') {
            let catalog = self.env_catalog(Some(catalog_id), surface.catalog_id.as_deref(), "Function call")?;
            if catalog.function(name).is_none() && !self.config.allow_unknown_elements {
                return Err(A2uiError::validation(format!("Unrecognized function '{name}'")).with_path(path));
            }
        }
        args.iter().try_for_each(|(_, arg)| self.check_template_call(surface, arg, catalog_id, path))
    }

    /// Tree rules over the merged components: cycles, dangling references, root, depth, composition constraints,
    /// `@index` only under list templates, orphans. `indices` maps the ids of this message to their position in it,
    /// for error paths under `at`.
    fn check_tree(
        &self,
        surface: &Surface,
        components: &Map<String, Value>,
        indices: &HashMap<String, usize>,
        at: &str,
    ) -> Result<()> {
        let config = self.config;
        let path_of = |id: &str| indices.get(id).map(|index| format!("{at}/{index}"));
        let mut edges: BTreeMap<&str, Vec<(&str, bool)>> = BTreeMap::new();
        let mut types: HashMap<&str, (&str, Option<&ComponentDef>)> = HashMap::new();
        for (id, component) in components {
            let Some(object) = component.as_object() else { continue };
            let def = self.def_for(surface, object)?;
            let name = object.get("component").and_then(Value::as_str).unwrap_or_default();
            types.insert(id, (name, def));
            let Some(def) = def else { continue };
            let templates: HashSet<&str> = reference_values(def, component)
                .into_iter()
                .filter_map(|list| list.get("componentId").and_then(Value::as_str))
                .collect();
            let children = component_refs(def, component).into_iter().map(|child| (child, templates.contains(child)));
            edges.insert(id, children.collect());
        }
        let mut state: HashMap<&str, u8> = HashMap::new();
        let starts = std::iter::once("root").chain(edges.keys().copied());
        for start in starts.filter(|start| edges.contains_key(start)) {
            visit(start, &edges, &mut state)?;
        }
        for (parent, children) in &edges {
            for (child, _) in children {
                if !components.contains_key(*child) && !config.allow_dangling_references {
                    let message =
                        format!("Dangling reference: component '{parent}' references missing component '{child}'");
                    let error = A2uiError::integrity(message);
                    return Err(match path_of(parent) {
                        Some(path) => error.with_path(path),
                        None => error,
                    });
                }
            }
        }
        if !components.contains_key("root") {
            if config.allow_missing_root {
                return Ok(());
            }
            return Err(A2uiError::validation(format!("Surface '{}' has no component with id 'root'", surface.id)));
        }
        let mut reachable: HashMap<&str, bool> = HashMap::new();
        let mut stack: Vec<(&str, &str, &str, bool, usize)> = vec![("root", "Surface", "Surface", false, 1)];
        while let Some((id, parent_id, parent_type, in_template, level)) = stack.pop() {
            if level > config.max_depth {
                let message = format!("Component tree is deeper than {} levels", config.max_depth);
                return Err(A2uiError::recursion(message).with_code(code::RECURSION_LIMIT_EXCEEDED));
            }
            let Some(&(name, def)) = types.get(id) else { continue };
            if let Some(allowed) = def.and_then(|def| def.allowed_parents.as_ref())
                && !allowed.iter().any(|allowed| allowed == parent_type)
            {
                let message = format!(
                    "Component '{id}' ({name}) cannot be placed under parent '{parent_id}' ({parent_type}). \
                     Allowed parents: {}.",
                    python_list(allowed)
                );
                let error = A2uiError::validation(message).with_code(code::UNALLOWED_PARENT);
                return Err(match path_of(id) {
                    Some(path) => error.with_path(path),
                    None => error,
                });
            }
            let seen_in_template = reachable.get(id).copied();
            if seen_in_template == Some(true) || seen_in_template == Some(in_template) {
                continue;
            }
            reachable.insert(id, in_template || seen_in_template.unwrap_or(false));
            if !in_template && uses_index(&components[id]) {
                let message = "@index function can only be evaluated inside a collection template iteration scope.";
                let error = A2uiError::validation(message);
                return Err(match path_of(id) {
                    Some(path) => error.with_path(path),
                    None => error,
                });
            }
            let children = edges.get(id).map(Vec::as_slice).unwrap_or_default();
            for &(child, template) in children.iter().rev() {
                stack.push((child, id, name, in_template || template, level + 1));
            }
            for &(child, _) in children {
                let Some(&(child_name, _)) = types.get(child) else { continue };
                if let Some(allowed) = def.and_then(|def| def.allowed_children.as_ref())
                    && !allowed.iter().any(|allowed| allowed == child_name)
                {
                    let message = format!(
                        "Container '{id}' ({name}) cannot contain child '{child}' ({child_name}). Allowed children: {}.",
                        python_list(allowed)
                    );
                    let error = A2uiError::validation(message).with_code(code::UNALLOWED_CHILD);
                    let slot = components[id].as_object().and_then(|object| child_slot(object, child));
                    return Err(match (path_of(id), slot) {
                        (Some(path), Some(slot)) => error.with_path(path + &slot),
                        (Some(path), None) => error.with_path(path),
                        _ => error,
                    });
                }
            }
        }
        if !config.allow_orphan_components
            && let Some(orphan) = components.keys().find(|id| !reachable.contains_key(id.as_str()))
        {
            let error = A2uiError::integrity(format!("Component '{orphan}' is not reachable from 'root'"));
            return Err(match path_of(orphan) {
                Some(path) => error.with_path(path),
                None => error,
            });
        }
        Ok(())
    }

    fn call_renderer_function(&self, call: &CallRendererFunction) -> std::result::Result<Value, FunctionError> {
        let reject = |message: String| FunctionError { code: code::INVALID_FUNCTION_CALL.into(), message };
        let object = call.call.as_object().expect("parsed as object");
        let Some(name) = object.get("@call").and_then(Value::as_str) else {
            return Err(reject("callFunction needs '@call'".into()));
        };
        let Some(catalog_id) = object.get("catalogId").and_then(Value::as_str) else {
            return Err(reject("callFunction needs 'catalogId'".into()));
        };
        let empty = Value::Object(Map::new());
        let (data, surface) = match &call.surface_id {
            Some(id) => match self.surface(id) {
                Some(surface) => (surface.data.root(), Some(surface)),
                None => return Err(reject(format!("No active surface '{id}'"))),
            },
            None => (&empty, None),
        };
        let Some(catalog) =
            self.catalogs.get(catalog_id).filter(|catalog| catalog.protocol_version == PROTOCOL_VERSION)
        else {
            return Err(reject(format!("Catalog not found: {catalog_id}")));
        };
        check_agent_callable(catalog, &call.call).map_err(reject)?;
        if !self.functions.has(name) || catalog.function(name).is_none() {
            return Err(reject(format!("Function '{name}' is not registered on this renderer")));
        }
        let env = Env::detached(data, &self.catalogs, &self.functions, surface.and_then(|s| s.catalog_id.as_deref()));
        let call_object = object.clone();
        env.call(&call_object, &Scope::root(), Mode::Binding, None).map_err(|error| FunctionError {
            code: if error.kind == ErrorKind::Catalog { code::INVALID_FUNCTION_CALL } else { code::EXECUTION_ERROR }
                .into(),
            message: error.message,
        })
    }

    /// An evaluation environment for `surface`, wired to the agent channel and the effect queue.
    pub fn env<'s>(&'s self, surface: &'s Surface) -> Env<'s> {
        Env {
            surface_id: &surface.id,
            data: surface.data.root(),
            catalogs: &self.catalogs,
            functions: &self.functions,
            default_catalog: surface.catalog_id.as_deref(),
            agent: Some(&surface.agent),
            outbox: Some(&self.outbox),
            effects: Some(&self.effects),
            pending: std::cell::Cell::new(false),
        }
    }

    /// The catalog definition of a stored component.
    pub fn component_def(&self, surface: &Surface, component: &Map<String, Value>) -> Option<&ComponentDef> {
        self.def_for(surface, component).ok().flatten()
    }

    /// Resolves a component instance and reports new evaluation errors to the agent (once each until the surface
    /// changes). Errors from agent functions were reported when their answer arrived.
    pub fn resolve(&self, surface: &Surface, id: &str, scope: &Scope) -> Option<Resolved> {
        let component = surface.component(id)?;
        let env = self.env(surface);
        let resolved = resolve_component(&env, self.component_def(surface, component), component, scope);
        for error in &resolved.errors {
            if error.function_call_id.is_none()
                && surface.reported.borrow_mut().insert(format!("{id}:{}", error.message))
            {
                let error = error.clone().with_surface(&surface.id).with_code(code::EXPRESSION_ERROR);
                self.outbox.borrow_mut().push(RendererMessage::Error(error));
            }
        }
        Some(resolved)
    }

    /// The instances `list` (a `ChildList` or id) expands to in `scope`.
    pub fn children(&self, surface: &Surface, list: &Value, scope: &Scope) -> Vec<(String, Scope)> {
        expand_children(&self.env(surface), list, scope)
    }

    /// The child instances of instance `id`: every `Child`/`ChildList` it holds, expanded in `scope`.
    pub fn child_instances(&self, surface: &Surface, id: &str, scope: &Scope) -> Vec<(String, Scope)> {
        let Some(component) = surface.components.get(id) else { return Vec::new() };
        let Some(def) = component.as_object().and_then(|object| self.component_def(surface, object)) else {
            return Vec::new();
        };
        let env = self.env(surface);
        reference_values(def, component).into_iter().flat_map(|list| expand_children(&env, list, scope)).collect()
    }

    /// Every instance reachable from `root`, depth first: `(instance key, component id, scope)`. Stops at cycles and
    /// at the depth limit.
    pub fn instances(&self, surface: &Surface) -> Vec<(String, String, Scope)> {
        let mut out = Vec::new();
        let mut stack = vec![("root".to_owned(), Scope::root(), 0usize)];
        let mut path: Vec<String> = Vec::new();
        while let Some((id, scope, level)) = stack.pop() {
            path.truncate(level);
            if level > self.config.max_depth || path.contains(&id) || !surface.components.contains_key(&id) {
                continue;
            }
            out.push((crate::resolve::instance_key(&id, &scope), id.clone(), scope.clone()));
            let children = self.child_instances(surface, &id, &scope);
            path.push(id);
            stack.extend(children.into_iter().rev().map(|(child, scope)| (child, scope, level + 1)));
        }
        out
    }

    /// Runs the action stored at `key` on instance `id` (a user gesture): an `event` is queued for the agent and
    /// returned; a `functionCall` runs locally (its data model writes applied) or on the agent. Failures are reported.
    pub fn dispatch_action(
        &mut self,
        surface_id: &str,
        id: &str,
        key: &str,
        scope: &Scope,
    ) -> Result<Option<ActionEvent>> {
        let surface = self.surface(surface_id).ok_or_else(|| not_found(surface_id))?;
        let component = surface.component(id).ok_or_else(|| A2uiError::validation(format!("No component '{id}'")))?;
        let action = component
            .get(key)
            .cloned()
            .ok_or_else(|| A2uiError::validation(format!("Component '{id}' has no '{key}'")))?;
        self.run_action(surface_id, id, &action, scope, None)
    }

    /// Runs an action value on behalf of instance `id` with optional `action.metadata` (see
    /// [`MessageProcessor::dispatch_action`]).
    pub fn run_action(
        &mut self,
        surface_id: &str,
        id: &str,
        action: &Value,
        scope: &Scope,
        metadata: Option<Value>,
    ) -> Result<Option<ActionEvent>> {
        let surface = self.surface(surface_id).ok_or_else(|| not_found(surface_id))?;
        let outcome = self.env(surface).action(action, id, scope, metadata);
        // Writes of steps that ran stay applied even when a later step fails.
        let writes: Vec<Effect> =
            self.effects.borrow_mut().extract_if(.., |effect| matches!(effect, Effect::Write { .. })).collect();
        for write in writes {
            if let Effect::Write { surface_id, path, value } = write {
                let surface = self.surface_mut(&surface_id).ok_or_else(|| not_found(&surface_id))?;
                surface.data.set(&path, value).map_err(|error| error.with_surface(&surface_id))?;
                touch(surface);
            }
        }
        let event = match outcome {
            Ok(event) => event,
            Err(error) => {
                let code = if error.code == code::INVALID_ACTION || error.function_call_id.is_some() {
                    error.code
                } else {
                    code::EXECUTION_ERROR
                };
                return Err(self.report(error.with_surface(surface_id).with_code(code)));
            }
        };
        if let Some(event) = &event {
            self.outbox.borrow_mut().push(RendererMessage::Action(event.clone()));
        }
        Ok(event)
    }

    /// Two-way binding: writes a user's input at `path` (relative to `scope`). Creates the path when missing.
    pub fn write(&mut self, surface_id: &str, path: &str, scope: &Scope, value: Value) -> Result<()> {
        let absolute = crate::data_model::resolve(&scope.path, path);
        let surface = self.surface_mut(surface_id).ok_or_else(|| not_found(surface_id))?;
        surface.data.set(&absolute, value)?;
        touch(surface);
        Ok(())
    }
}

fn touch(surface: &mut Surface) {
    surface.version += 1;
    surface.reported.borrow_mut().clear();
}

fn not_found(surface_id: &str) -> A2uiError {
    A2uiError::integrity(format!("Surface not found for message: {surface_id}")).with_surface(surface_id)
}

/// `['a', 'b']`, the reference validators' spelling.
fn python_list(items: &[String]) -> String {
    format!("[{}]", items.iter().map(|item| format!("'{item}'")).collect::<Vec<_>>().join(", "))
}

fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Value::Object(object) => 1 + object.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

fn visit<'a>(
    id: &'a str,
    edges: &BTreeMap<&'a str, Vec<(&'a str, bool)>>,
    state: &mut HashMap<&'a str, u8>,
) -> Result<()> {
    match state.get(id) {
        Some(1) => return Err(A2uiError::recursion(format!("Circular reference detected at component '{id}'"))),
        Some(_) => return Ok(()),
        None => {}
    }
    state.insert(id, 1);
    for (child, _) in edges.get(id).into_iter().flatten() {
        visit(child, edges, state)?;
    }
    state.insert(id, 2);
    Ok(())
}

/// Where a parent holds `child`: `/children/2` for a list, `/child` for a single reference.
fn child_slot(parent: &Map<String, Value>, child: &str) -> Option<String> {
    parent.iter().find_map(|(key, value)| match value {
        Value::String(id) if id == child && key != "id" && key != "component" => Some(format!("/{key}")),
        Value::Array(ids) => {
            ids.iter().position(|id| id.as_str() == Some(child)).map(|index| format!("/{key}/{index}"))
        }
        _ => None,
    })
}

/// Whether a component calls `@index` anywhere outside nested template scopes.
fn uses_index(value: &Value) -> bool {
    match value {
        Value::Object(object) => {
            object.get("@call").and_then(Value::as_str) == Some("@index") || object.values().any(uses_index)
        }
        Value::Array(items) => items.iter().any(uses_index),
        Value::String(text) => text.contains("${@index"),
        _ => false,
    }
}

/// Whether a literal argument fits the declared JSON type; bindings and calls are checked when they run.
fn literal_matches(schema: &Value, value: &Value) -> bool {
    if value.get("@path").is_some() || value.get("@call").is_some() {
        return true;
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => value.is_string(),
        Some("number") => value.is_number(),
        Some("integer") => value.as_f64().is_some_and(|number| number.fract() == 0.0),
        Some("boolean") => value.is_boolean(),
        Some("array") => value.is_array(),
        Some("object") => value.is_object(),
        _ => true,
    }
}

/// What a literal property value should have been, when it does not fit its declared type or enum.
fn literal_mismatch(def: &ComponentDef, key: &str, schema: &Value, value: &Value) -> Option<String> {
    if value.get("@path").is_some() || value.get("@call").is_some() {
        return None;
    }
    let fits = match def.dynamic.get(key) {
        Some(DynKind::String) => value.is_string(),
        Some(DynKind::Number) => value.is_number(),
        Some(DynKind::Boolean) => value.is_boolean(),
        Some(DynKind::StringList) => value.as_array().is_some_and(|items| items.iter().all(Value::is_string)),
        None => literal_matches(schema, value),
    };
    if !fits {
        return Some(match def.dynamic.get(key) {
            Some(kind) => format!("a {kind:?} or a binding"),
            None => format!("of type {}", schema.get("type").and_then(Value::as_str).unwrap_or("?")),
        });
    }
    let allowed = schema.get("enum").and_then(Value::as_array)?;
    (!allowed.contains(value)).then(|| format!("one of {}", Value::Array(allowed.clone())))
}

/// `callRendererFunction` may run only functions the catalog lets the agent call, and so may every call nested in
/// its arguments. Functions needing user activation never run for the agent.
fn check_agent_callable(catalog: &Catalog, call: &Value) -> std::result::Result<(), String> {
    match call {
        Value::Object(object) => {
            if let Some(name) = object.get("@call").and_then(Value::as_str)
                && !name.starts_with('@')
            {
                let Some(def) = catalog.function(name) else {
                    return Err(format!("Function '{name}' is not registered in catalog '{}'", catalog.id));
                };
                if !def.allowed_callers.agent_may_call() {
                    return Err(format!(
                        "Function '{name}' cannot be called by agent (allowedCallers is rendererOnly)."
                    ));
                }
                if def.requires_user_activation {
                    return Err(format!("Function '{name}' requires user activation"));
                }
                if name == "formatString"
                    && let Some(Value::String(template)) = object.get("args").and_then(|args| args.get("value"))
                {
                    for part in parse_template(template).map_err(|error| error.message)? {
                        check_template_callable(catalog, &part)?;
                    }
                }
            }
            object.values().try_for_each(|value| check_agent_callable(catalog, value))
        }
        Value::Array(items) => items.iter().try_for_each(|item| check_agent_callable(catalog, item)),
        _ => Ok(()),
    }
}

fn check_template_callable(catalog: &Catalog, expr: &Expr) -> std::result::Result<(), String> {
    let Expr::Call { name, args } = expr else { return Ok(()) };
    if !name.starts_with('@') {
        let def = catalog.function(name).ok_or_else(|| format!("Function '{name}' is not registered"))?;
        if !def.allowed_callers.agent_may_call() || def.requires_user_activation {
            return Err(format!("Function '{name}' cannot be called by agent"));
        }
    }
    args.iter().try_for_each(|(_, arg)| check_template_callable(catalog, arg))
}

/// Aliases the Basic Catalog under another id (test fixtures that name it `"basic"`).
pub fn basic_as(id: &str) -> Arc<Catalog> {
    if id == BASIC_CATALOG_ID { Catalog::basic() } else { Arc::new(Catalog::basic().with_id(id)) }
}
