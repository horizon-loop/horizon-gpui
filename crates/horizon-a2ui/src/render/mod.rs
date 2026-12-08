//! GPUI side. [`A2uiSession`] owns the [`MessageProcessor`] and forwards renderer → agent messages to the host's
//! [`A2uiHost`]; [`A2uiSurface`] draws one surface with HorizonUI components and turns the user's input into data
//! model writes (two-way bindings) and actions.
//!
//! Each render resolves the surface into a [`Node`] tree (bindings, calls and checks evaluated, list templates
//! expanded), then draws it: [`basic`] holds the Basic Catalog's 18 components (with the HorizonUI catalog's extra
//! props on the six it extends), [`horizon`] the HorizonUI components.
//!
//! The renderers also draw other generative UI runtimes: [`A2uiSurface::with_tree`] draws the [`Node`]s a
//! [`SurfaceTree`] builds (horizon-openui's OpenUI Lang elements), and each node's [`NodeSource`] takes its two-way
//! props and actions instead of a data model.

pub mod basic;
pub mod horizon;
mod icons;

use horizon_core::sp;
use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{
    AnyElement, AnyEntity, App, AppContext, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, div, px,
};
use horizon_core::prelude::*;
use serde_json::{Map, Value, json};

use crate::catalog::reference_values;
use crate::error::A2uiError;
use crate::eval::{Effect, Scope};
use crate::message::RendererMessage;
use crate::processor::{MessageProcessor, Surface};
use crate::resolve::{Resolved, expand_children, instance_key};

pub use icons::icon_for;

/// The host's side of the agent connection: receives every renderer → agent message (`action`,
/// `callAgentFunction`, `rendererFunctionResponse`, `error`). `data_model` is the `a2uiRendererDataModel` transport
/// metadata, present when the message's surface was created with `sendDataModel`.
pub trait A2uiHost {
    fn send(&self, message: RendererMessage, data_model: Option<Value>, cx: &mut App);
}

/// Owns the processor; every change notifies the surfaces drawing it, and every outbound message goes to the host.
pub struct A2uiSession {
    processor: MessageProcessor,
    host: Option<Rc<dyn A2uiHost>>,
}

impl A2uiSession {
    pub fn new(processor: MessageProcessor) -> Self {
        A2uiSession { processor, host: None }
    }

    pub fn with_host(mut self, host: Rc<dyn A2uiHost>) -> Self {
        self.host = Some(host);
        self
    }

    pub fn processor(&self) -> &MessageProcessor {
        &self.processor
    }

    /// For setup (catalogs, renderer functions). Call [`A2uiSession::flush`] after changing surfaces through it.
    pub fn processor_mut(&mut self) -> &mut MessageProcessor {
        &mut self.processor
    }

    /// Applies agent messages (JSON, a JSON array, or JSON Lines); see [`MessageProcessor::process_str`].
    pub fn process_str(&mut self, text: &str, cx: &mut Context<Self>) -> Vec<A2uiError> {
        let errors = self.processor.process_str(text);
        self.flush(cx);
        cx.notify();
        errors
    }

    /// Applies one message value (or an array of them).
    pub fn process(&mut self, message: &Value, cx: &mut Context<Self>) -> Result<(), A2uiError> {
        let outcome = self.processor.process(message);
        self.flush(cx);
        cx.notify();
        outcome
    }

    /// Two-way binding: the user's input written at `path` (relative to `scope`).
    pub fn write(&mut self, surface_id: &str, path: &str, scope: &Scope, value: Value, cx: &mut Context<Self>) {
        if let Err(error) = self.processor.write(surface_id, path, scope, value) {
            self.send(RendererMessage::Error(error), cx);
        }
        cx.notify();
    }

    /// The user triggered the action at `key` of instance `id`; `metadata` becomes `action.metadata`.
    pub fn dispatch(
        &mut self,
        surface_id: &str,
        id: &str,
        key: &str,
        scope: &Scope,
        metadata: Option<Value>,
        cx: &mut Context<Self>,
    ) {
        let action = self
            .processor
            .surface(surface_id)
            .and_then(|surface| surface.component(id))
            .and_then(|c| c.get(key))
            .cloned();
        if let Some(action) = action {
            // Failures are queued as `error` messages by the processor.
            let _ = self.processor.run_action(surface_id, id, &action, scope, metadata);
        }
        self.flush(cx);
        cx.notify();
    }

    /// Sends queued outbound messages to the host and performs queued effects (opening URLs).
    pub fn flush(&mut self, cx: &mut Context<Self>) {
        for effect in self.processor.drain_effects() {
            if let Effect::OpenUrl(url) = effect {
                cx.open_url(&url);
            }
        }
        for message in self.processor.drain_outbox() {
            self.send(message, cx);
        }
    }

    fn send(&self, message: RendererMessage, cx: &mut App) {
        let Some(host) = self.host.clone() else { return };
        let surface_id = match &message {
            RendererMessage::Action(action) => Some(action.surface_id.as_str()),
            RendererMessage::CallAgentFunction { surface_id, .. } => Some(surface_id.as_str()),
            RendererMessage::Error(error) => error.surface_id.as_deref(),
            RendererMessage::RendererFunctionResponse { .. } => None,
        };
        let data_model = surface_id
            .and_then(|id| self.processor.surface(id))
            .filter(|surface| surface.send_data_model)
            .map(|surface| json!({ "version": "1.0", "surfaces": { surface.id.clone(): surface.data.root() } }));
        host.send(message, data_model, cx);
    }
}

/// Where a node's two-way props write and its actions run when it does not come from an A2UI surface: another
/// generative UI runtime (horizon-openui's OpenUI Lang elements) drawn with these renderers.
pub trait NodeBinding {
    /// `key` is two-way: the user's input goes to [`NodeBinding::write`], not to view state.
    fn is_bound(&self, key: &str) -> bool;
    /// The user's input for a two-way prop.
    fn write(&self, key: &str, value: Value, window: &mut Window, cx: &mut App);
    fn has_action(&self, key: &str) -> bool;
    /// The user triggered the action at `key`; `item` is the item data a view attaches (`null` for none).
    fn run(&self, key: &str, item: Value, window: &mut Window, cx: &mut App);
}

/// A [`Node`]'s [`NodeBinding`].
#[derive(Clone)]
pub struct NodeSource(pub Rc<dyn NodeBinding>);

impl std::fmt::Debug for NodeSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NodeSource")
    }
}

/// One resolved component instance and its child instances.
#[derive(Clone, Debug)]
pub struct Node {
    /// Instance key, unique in the surface: the component id plus `_<index>` per enclosing list template.
    pub key: SharedString,
    pub id: String,
    pub component: String,
    pub scope: Scope,
    pub resolved: Resolved,
    /// The component as the agent sent it (bindings, actions).
    pub raw: Map<String, Value>,
    /// Child instances by the property that holds them (`children`, `child`, `tabs`, `trigger`, ...).
    pub slots: Vec<(String, Vec<Node>)>,
    /// A referenced component that has not arrived yet (progressive rendering).
    pub missing: bool,
    /// Where two-way props and actions go when the node is not an A2UI instance; `None` for A2UI.
    pub source: Option<NodeSource>,
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.resolved.props.get(key).filter(|value| !value.is_null())
    }

    pub fn text(&self, key: &str) -> SharedString {
        self.resolved.text(key).into()
    }

    /// Non-empty text.
    pub fn opt_text(&self, key: &str) -> Option<SharedString> {
        Some(self.resolved.text(key)).filter(|text| !text.is_empty()).map(Into::into)
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.resolved.str(key)
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.resolved.bool(key)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.bool(key).unwrap_or(false)
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.resolved.number(key)
    }

    pub fn slot(&self, key: &str) -> &[Node] {
        self.slots.iter().find(|(slot, _)| slot == key).map_or(&[], |(_, nodes)| nodes.as_slice())
    }

    pub fn first(&self, key: &str) -> Option<&Node> {
        self.slot(key).first()
    }

    /// The data path a property is bound to (`{"@path": ...}`), for two-way bindings.
    pub fn binding(&self, key: &str) -> Option<&str> {
        self.raw.get(key)?.get("@path")?.as_str()
    }

    pub fn has_action(&self, key: &str) -> bool {
        match &self.source {
            Some(source) => source.0.has_action(key),
            None => self.raw.get(key).is_some_and(Value::is_object),
        }
    }

    /// `key` is two-way: bound to a data path (A2UI) or written through the node's source.
    pub fn is_bound(&self, key: &str) -> bool {
        match &self.source {
            Some(source) => source.0.is_bound(key),
            None => self.binding(key).is_some(),
        }
    }

    /// An element id unique in the surface: `<key>/<suffix>`.
    pub fn eid(&self, suffix: &str) -> ElementId {
        ElementId::Name(format!("{}/{suffix}", self.key).into())
    }

    /// The first text a subtree shows (a button's label from its `Text` child).
    pub fn label(&self) -> Option<SharedString> {
        if self.component == "Text" {
            return self.opt_text("text");
        }
        self.opt_text("label").or_else(|| self.slots.iter().flat_map(|(_, nodes)| nodes).find_map(Node::label))
    }

    /// The first icon a subtree shows.
    pub fn icon(&self) -> Option<IconName> {
        if self.component == "Icon" {
            return self.str("name").and_then(icon_for);
        }
        self.slots.iter().flat_map(|(_, nodes)| nodes).find_map(Node::icon)
    }
}

/// Builds the node tree of `surface` from `root`.
pub fn tree(processor: &MessageProcessor, surface: &Surface) -> Option<Node> {
    surface.has_root().then(|| build(processor, surface, "root", &Scope::root(), &mut Vec::new()))
}

fn build(processor: &MessageProcessor, surface: &Surface, id: &str, scope: &Scope, path: &mut Vec<String>) -> Node {
    let key: SharedString = instance_key(id, scope).into();
    let mut node = Node {
        key,
        id: id.to_owned(),
        component: String::new(),
        scope: scope.clone(),
        resolved: Resolved::default(),
        raw: Map::new(),
        slots: Vec::new(),
        missing: true,
        source: None,
    };
    let Some(component) = surface.component(id) else { return node };
    node.missing = false;
    node.raw = component.clone();
    node.component = component.get("component").and_then(Value::as_str).unwrap_or_default().to_owned();
    // A cycle or runaway depth renders the repeated instance as missing instead of recursing.
    if path.iter().any(|seen| seen == id) || path.len() > processor.validation().max_depth {
        node.missing = true;
        return node;
    }
    node.resolved = processor.resolve(surface, id, scope).unwrap_or_default();
    let Some(def) = processor.component_def(surface, component) else { return node };
    let env = processor.env(surface);
    let raw = Value::Object(component.clone());
    path.push(id.to_owned());
    for reference in &def.refs {
        let Some(crate::catalog::RefStep::Key(slot)) = reference.steps.first() else { continue };
        let single = crate::catalog::ComponentDef { refs: vec![reference.clone()], ..def.clone() };
        let children: Vec<Node> = reference_values(&single, &raw)
            .into_iter()
            .flat_map(|list| expand_children(&env, list, scope))
            .map(|(child, child_scope)| build(processor, surface, &child, &child_scope, path))
            .collect();
        match node.slots.iter_mut().find(|(key, _)| key == slot) {
            Some((_, nodes)) => nodes.extend(children),
            None => node.slots.push((slot.clone(), children)),
        }
    }
    path.pop();
    node
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type Writer = Rc<dyn Fn(Value, &mut Window, &mut App)>;
type ItemHandler = Rc<dyn Fn(Value, &mut Window, &mut App)>;

/// The node tree a surface draws when it does not draw an A2UI surface: another generative UI runtime's elements
/// (horizon-openui's OpenUI Lang) drawn with the same renderers. Called once per frame: keep the tree while its
/// source has not changed.
pub trait SurfaceTree {
    fn root(&self, cx: &App) -> Option<Rc<Node>>;
}

/// Draws one surface of a session.
pub struct A2uiSurface {
    session: Entity<A2uiSession>,
    surface_id: SharedString,
    /// Set for a surface built with [`A2uiSurface::with_tree`]: it draws this tree instead of the session's surface.
    tree: Option<Rc<dyn SurfaceTree>>,
    this: WeakEntity<A2uiSurface>,
    /// Stateful HorizonUI widgets (text fields, sliders) per instance, created on first draw.
    widgets: HashMap<(SharedString, &'static str, TypeId), AnyEntity>,
    /// View state the agent does not own: values of unbound inputs, the open tab, a modal's open flag.
    local: HashMap<(SharedString, String), Value>,
    drawn: HashSet<(SharedString, &'static str, TypeId)>,
    _observe: Subscription,
}

impl A2uiSurface {
    pub fn new(session: Entity<A2uiSession>, surface_id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&session, |_, _, cx| cx.notify());
        A2uiSurface {
            session,
            surface_id: surface_id.into(),
            tree: None,
            this: cx.entity().downgrade(),
            widgets: HashMap::new(),
            local: HashMap::new(),
            drawn: HashSet::new(),
            _observe: observe,
        }
    }

    /// A surface that draws `tree`'s nodes. Their two-way props and actions go to each node's [`NodeSource`];
    /// whoever owns the tree notifies this view when it changes. `surface_id` names the surface's element ids.
    pub fn with_tree(surface_id: impl Into<SharedString>, tree: Rc<dyn SurfaceTree>, cx: &mut Context<Self>) -> Self {
        let session = cx.new(|_| A2uiSession::new(MessageProcessor::default()));
        let mut surface = A2uiSurface::new(session, surface_id, cx);
        surface.tree = Some(tree);
        surface
    }

    pub fn session(&self) -> &Entity<A2uiSession> {
        &self.session
    }

    pub fn surface_id(&self) -> &SharedString {
        &self.surface_id
    }

    /// Draws a node and everything under it, with its accessibility attributes and flex weight.
    pub fn child(&mut self, node: &Node, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if node.missing {
            return placeholder(node, cx);
        }
        let element = basic::render(self, node, window, cx)
            .or_else(|| horizon::render(self, node, window, cx))
            .unwrap_or_else(|| unknown(node, cx));
        let a11y = &node.resolved.a11y;
        let element = if a11y.label.is_some() || a11y.description.is_some() {
            let mut wrapper = div().id(node.eid("a11y")).role(role_for(&node.component)).flex().flex_col();
            if let Some(label) = &a11y.label {
                wrapper = wrapper.aria_label(SharedString::from(label.clone()));
            }
            if let Some(description) = &a11y.description {
                wrapper = wrapper.aria_description(SharedString::from(description.clone()));
            }
            wrapper.child(element).into_any_element()
        } else {
            element
        };
        match node.number("weight").filter(|weight| *weight > 0.0) {
            Some(weight) => {
                let mut cell = div().flex().flex_col().min_w_0().min_h_0().flex_basis(px(0.));
                cell.style().flex_grow = Some(weight as f32);
                cell.child(element).into_any_element()
            }
            None => element,
        }
    }

    pub fn children(&mut self, nodes: &[Node], window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        nodes.iter().map(|node| self.child(node, window, cx)).collect()
    }

    /// The nodes of slot `key` drawn.
    pub fn slot(&mut self, node: &Node, key: &str, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.children(node.slot(key), window, cx)
    }

    /// A property's current value: the view's own value for an unbound input the user changed, else the resolved one.
    pub fn value(&self, node: &Node, key: &str) -> Value {
        if !node.is_bound(key)
            && let Some(local) = self.local.get(&(node.key.clone(), key.to_owned()))
        {
            return local.clone();
        }
        node.get(key).cloned().unwrap_or(Value::Null)
    }

    /// View state of an instance (`selectedTab`, `open`).
    pub fn local(&self, node: &Node, key: &str) -> Option<&Value> {
        self.local.get(&(node.key.clone(), key.to_owned()))
    }

    /// Sets view state of an instance and redraws.
    pub fn set_local(&self, node: &Node, key: &str) -> Writer {
        let this = self.this.clone();
        let slot = (node.key.clone(), key.to_owned());
        Rc::new(move |value, _, cx| {
            let slot = slot.clone();
            let _ = this.update(cx, |view, cx| {
                view.local.insert(slot, value);
                cx.notify();
            });
        })
    }

    /// Writes the user's input for `key`: to the bound data path (two-way binding), or to view state when the
    /// property is a literal.
    pub fn writer(&self, node: &Node, key: &str) -> Writer {
        if let Some(source) = node.source.clone().filter(|source| source.0.is_bound(key)) {
            let key = key.to_owned();
            return Rc::new(move |value, window, cx| source.0.write(&key, value, window, cx));
        }
        let Some(path) = node.binding(key).map(str::to_owned) else { return self.set_local(node, key) };
        let session = self.session.clone();
        let surface_id = self.surface_id.clone();
        let scope = node.scope.clone();
        Rc::new(move |value, _, cx| {
            session.update(cx, |session, cx| session.write(&surface_id, &path, &scope, value, cx));
        })
    }

    /// Runs the action at `key` (none when the component has no such action).
    pub fn action(&self, node: &Node, key: &str) -> Option<Handler> {
        let run = self.action_with(node, key)?;
        Some(Rc::new(move |window, cx| run(Value::Null, window, cx)))
    }

    /// Runs the action at `key` for one item: `item` goes to the agent in `action.metadata.extensions.horizonui`.
    pub fn action_with(&self, node: &Node, key: &str) -> Option<ItemHandler> {
        if !node.has_action(key) {
            return None;
        }
        if let Some(source) = node.source.clone() {
            let key = key.to_owned();
            return Some(Rc::new(move |item: Value, window: &mut Window, cx: &mut App| {
                source.0.run(&key, item, window, cx)
            }));
        }
        let session = self.session.clone();
        let surface_id = self.surface_id.clone();
        let (id, key, scope) = (node.id.clone(), key.to_owned(), node.scope.clone());
        Some(Rc::new(move |item: Value, _: &mut Window, cx: &mut App| {
            let metadata = (!item.is_null()).then(|| json!({ "extensions": { "horizonui": item } }));
            session.update(cx, |session, cx| session.dispatch(&surface_id, &id, &key, &scope, metadata, cx));
        }))
    }

    /// The stateful widget `kind` of an instance, created on first use.
    pub fn widget<T: 'static>(
        &mut self,
        node: &Node,
        kind: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
        create: impl FnOnce(&mut Window, &mut Context<T>) -> T,
    ) -> Entity<T> {
        let slot = (node.key.clone(), kind, TypeId::of::<T>());
        self.drawn.insert(slot.clone());
        if let Some(entity) = self.widgets.get(&slot).and_then(|entity| entity.clone().downcast::<T>().ok()) {
            return entity;
        }
        let entity = cx.new(|cx| create(window, cx));
        self.widgets.insert(slot, entity.clone().into_any());
        entity
    }
}

impl Render for A2uiSurface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (root, outbound) = match &self.tree {
            Some(tree) => (tree.root(cx), false),
            None => {
                let session = self.session.read(cx);
                let processor = session.processor();
                let root = processor.surface(&self.surface_id).and_then(|surface| tree(processor, surface));
                (root.map(Rc::new), processor.has_outbound())
            }
        };
        if outbound {
            // Evaluation queued agent calls or errors; send them once this frame is done.
            let session = self.session.clone();
            cx.defer(move |cx| session.update(cx, |session, cx| session.flush(cx)));
        }
        self.drawn.clear();
        let content = match &root {
            Some(root) => self.child(root, window, cx),
            None => div().into_any_element(),
        };
        let drawn = std::mem::take(&mut self.drawn);
        self.widgets.retain(|slot, _| drawn.contains(slot));
        div().id(ElementId::Name(format!("a2ui/{}", self.surface_id).into())).flex().flex_col().min_w_0().child(content)
    }
}

/// The accessibility role a component maps to.
fn role_for(component: &str) -> gpui::Role {
    use gpui::Role;
    match component {
        "Button" | "IconButton" => Role::Button,
        "Link" => Role::Link,
        "TextField" | "TextArea" | "NumberField" | "DateTimeInput" => Role::TextInput,
        "CheckBox" | "Checkbox" => Role::CheckBox,
        "Switch" => Role::Switch,
        "Slider" => Role::Slider,
        "ChoicePicker" | "RadioGroup" => Role::RadioGroup,
        "Image" | "Avatar" => Role::Image,
        "Icon" => Role::Image,
        "Text" | "Markdown" => Role::Label,
        "Tabs" => Role::TabList,
        "List" => Role::List,
        "Modal" => Role::Dialog,
        "ProgressBar" => Role::ProgressIndicator,
        _ => Role::Group,
    }
}

/// A referenced component that has not arrived: a quiet skeleton line (progressive rendering).
fn placeholder(node: &Node, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(node.eid("pending"))
        .h(px(theme.text.md.line_height))
        .w(sp(120.))
        .rounded(px(theme.radius.control))
        .bg(theme.color.fg.opacity(0.06))
        .into_any_element()
}

/// A component no renderer knows (only reachable with relaxed validation).
fn unknown(node: &Node, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(px(theme.text.sm.size))
        .text_color(theme.color.fg_subtle)
        .child(SharedString::from(format!("Unsupported component {}", node.component)))
        .into_any_element()
}
