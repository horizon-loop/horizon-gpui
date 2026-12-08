//! GPUI side. [`OpenUiSession`] owns a message's [`Runtime`] and forwards its events, state and errors to the
//! host's [`OpenUiHost`] and its tool calls to [`OpenUiTools`]; [`OpenUiSurface`] draws the evaluated elements with
//! `horizon-a2ui`'s renderers, the views the A2UI surfaces draw.
//!
//! Each render builds the [`Node`] tree from the evaluated root as the web's `@horizonloop/a2ui/openui` hands its views
//! their props (`packages/a2ui/src/openui.tsx`):
//!
//! - every element in the props (a child slot, a list of children, a component inside a list item: `tabs[i].child`,
//!   `items[i].content`) is a child node with its path from the root as id (`root/children.0/tabs.1.child`); the prop
//!   holds that id where an A2UI component holds a child id;
//! - two-way props are state fields named `<statement or component>.<prop>` (react-lang `useStateField`): a bound
//!   `$variable` is read and written, a literal is the field's first value;
//! - an action prop runs with the label `<Component>.<prop>`, plus ` <JSON args>` when the view attaches item data;
//! - validation rules check the component's first two-way prop: the first failing rule shows once the user has changed
//!   the value (HorizonUI's library has no form);
//! - any other prop a view writes (an open tab, an expanded item) is view state, as in A2UI.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gpui::{App, AppContext, Context, Entity, IntoElement, Render, SharedString, Subscription, Task, WeakEntity, Window};
use horizon_a2ui::render::{NodeBinding, NodeSource, SurfaceTree};
use horizon_a2ui::{A2uiSurface, Resolved, Scope};
use serde_json::{Map, Value as Json, json};

use crate::lang::queries::ToolFailure;
use crate::lang::value::json_number;
use crate::lang::{Element, Library, OpenUiError, Value, parse_structured_rules, validate};
use crate::runtime::{ActionEvent, Runtime};
use horizon_a2ui::render::Node;

/// The host's side of a message: what the user does and what goes wrong.
pub trait OpenUiHost {
    /// An action event: `continue_conversation` (send its message to the assistant), `open_url`, a custom action.
    fn action(&self, event: ActionEvent, cx: &mut App);

    /// The current errors once the stream has ended (an empty list when a new stream begins): send them to the
    /// model to fix its program.
    fn errors(&self, _errors: &[OpenUiError], _cx: &mut App) {}

    /// The state after a user edit or a `@Set` / `@Reset`: persist it to restore the message later
    /// ([`OpenUiSession::with_state`]).
    fn state(&self, _state: &Json, _cx: &mut App) {}
}

/// What `Query(...)` and `Mutation(...)` call: a tool by name with JSON args.
pub trait OpenUiTools {
    fn call(&self, tool: &str, args: Json, cx: &mut App) -> Task<Result<Json, ToolFailure>>;
}

/// The shortest polling interval a `Query` may ask for, in seconds.
const MIN_REFRESH_SECONDS: f64 = 1.0;

/// One OpenUI Lang message's runtime as a GPUI entity: every change notifies the surfaces drawing it, every event
/// goes to the host.
pub struct OpenUiSession {
    runtime: Runtime,
    host: Option<Rc<dyn OpenUiHost>>,
    tools: Option<Rc<dyn OpenUiTools>>,
    polls: HashMap<String, (u64, Task<()>)>,
}

impl OpenUiSession {
    /// A session for `library`: HorizonUI's is [`crate::library`].
    pub fn new(library: Library) -> Self {
        OpenUiSession { runtime: Runtime::new(library, false), host: None, tools: None, polls: HashMap::new() }
    }

    pub fn with_host(mut self, host: Rc<dyn OpenUiHost>) -> Self {
        self.host = Some(host);
        self
    }

    /// The tools queries and mutations call; without them queries read their defaults.
    pub fn with_tools(mut self, tools: Rc<dyn OpenUiTools>) -> Self {
        self.tools = Some(tools);
        self.runtime.set_tools(true);
        self
    }

    /// Restores a state the host saved from [`OpenUiHost::state`].
    pub fn with_state(mut self, state: &Json) -> Self {
        if let Value::Obj(state) = Value::from_json(state) {
            self.runtime.restore(&state);
        }
        self
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }

    /// The whole message so far: appended when it extends the last text, otherwise replacing it; `streaming` false
    /// ends the stream (queries run, errors are reported).
    pub fn update(&mut self, text: &str, streaming: bool, cx: &mut Context<Self>) {
        self.runtime.update(text, streaming);
        self.flush(cx);
    }

    /// Appends a streamed chunk.
    pub fn append(&mut self, delta: &str, cx: &mut Context<Self>) {
        self.runtime.append(delta);
        self.flush(cx);
    }

    /// Ends the stream.
    pub fn finish(&mut self, cx: &mut Context<Self>) {
        self.runtime.finish();
        self.flush(cx);
    }

    /// The user's input for a two-way prop bound to `$variable` or stored under a field name.
    pub(crate) fn write(&mut self, element: &Element, prop: &str, checked: bool, value: Value, cx: &mut Context<Self>) {
        match element.props.get(prop) {
            Some(Value::Assign(assign)) => {
                let assign = assign.clone();
                self.runtime.write_binding(&assign, value);
            }
            _ => self.runtime.set_field(None, None, &field_name(element, prop), value),
        }
        if checked {
            self.runtime.touch(&field_name(element, prop));
        }
        self.flush(cx);
    }

    /// A press: the action's plan runs, or without one `label` goes to the assistant.
    pub fn press(&mut self, label: &str, action: Option<&Value>, cx: &mut Context<Self>) {
        self.runtime.press(label, action, None);
        self.flush(cx);
    }

    /// Fetches the failed queries again.
    pub fn retry_queries(&mut self, cx: &mut Context<Self>) {
        self.runtime.retry_queries();
        self.flush(cx);
    }

    /// Delivers what the runtime produced: events, state and errors to the host, tool calls to the tools.
    fn flush(&mut self, cx: &mut Context<Self>) {
        let events = self.runtime.take_events();
        let state = self.runtime.take_state_update();
        let errors = self.runtime.take_errors();
        if let Some(host) = self.host.clone() {
            for event in events {
                host.action(event, cx);
            }
            if let Some(state) = state {
                host.state(&state.to_json(), cx);
            }
            if let Some(errors) = errors {
                host.errors(&errors, cx);
            }
        }
        let calls = self.runtime.take_calls();
        if let Some(tools) = self.tools.clone() {
            for call in calls {
                let task = tools.call(&call.tool, call.args.to_json(), cx);
                cx.spawn(async move |this: WeakEntity<Self>, cx| {
                    let outcome = task.await.map(|json| Value::from_json(&json));
                    let _ = this.update(cx, |session, cx| {
                        session.runtime.complete_call(call.id, outcome);
                        session.flush(cx);
                    });
                })
                .detach();
            }
        }
        self.schedule_polls(cx);
        cx.notify();
    }

    fn schedule_polls(&mut self, cx: &mut Context<Self>) {
        let wanted: HashMap<String, u64> = self
            .runtime
            .polling()
            .into_iter()
            .map(|(id, seconds)| (id, (seconds.max(MIN_REFRESH_SECONDS) * 1000.0) as u64))
            .collect();
        self.polls.retain(|id, (ms, _)| wanted.get(id) == Some(ms));
        for (id, ms) in wanted {
            if self.polls.contains_key(&id) {
                continue;
            }
            let query = id.clone();
            let task = cx.spawn(async move |this: WeakEntity<Self>, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_millis(ms)).await;
                    let alive = this.update(cx, |session, cx| {
                        session.runtime.poll(&query);
                        session.flush(cx);
                    });
                    if alive.is_err() {
                        return;
                    }
                }
            });
            self.polls.insert(id, (ms, task));
        }
    }
}

/// `<statement or component>.<prop>`: a two-way prop's state field (react-lang `useStateField`).
fn field_name(element: &Element, prop: &str) -> String {
    format!("{}.{prop}", element.statement_id.as_deref().unwrap_or(&element.type_name))
}

/// What an action prop reads as in the views: they only test that one is there.
fn action_marker() -> Json {
    json!({ "openui": "action" })
}

/// An evaluated action or a non-empty list of them: what the views run. A data object with a `steps` list (a
/// Blueprint flow) is data.
fn is_action(value: &Value) -> bool {
    let plan = |v: &Value| matches!(v, Value::Plan(_));
    plan(value) || value.as_array().is_some_and(|items| !items.is_empty() && items.iter().all(plan))
}

/// One element's writes and actions, routed to its session.
struct Binding {
    session: WeakEntity<OpenUiSession>,
    element: Rc<Element>,
    bound: Vec<String>,
    actions: Vec<String>,
    checked: Option<String>,
}

impl NodeBinding for Binding {
    fn is_bound(&self, key: &str) -> bool {
        self.bound.iter().any(|b| b == key)
    }

    fn write(&self, key: &str, value: Json, _window: &mut Window, cx: &mut App) {
        let element = self.element.clone();
        let (key, checked) = (key.to_owned(), self.checked.as_deref() == Some(key));
        let _ = self.session.update(cx, |session, cx| {
            session.write(&element, &key, checked, Value::from_json(&value), cx);
        });
    }

    fn has_action(&self, key: &str) -> bool {
        self.element
            .props
            .get(key)
            .is_some_and(|v| (!v.is_nullish() && self.actions.iter().any(|a| a == key)) || is_action(v))
    }

    fn run(&self, key: &str, item: Json, _window: &mut Window, cx: &mut App) {
        // The web's `trigger("<Component>.<prop>" + (args ? " " + JSON.stringify(args) : ""), formName, action)`.
        let label = match &item {
            Json::Null => format!("{}.{key}", self.element.type_name),
            args => format!("{}.{key} {args}", self.element.type_name),
        };
        let action = self.element.props.get(key).cloned();
        let _ = self.session.update(cx, |session, cx| session.press(&label, action.as_ref(), cx));
    }
}

/// Builds the node tree of a session's evaluated root.
struct Builder<'a> {
    runtime: &'a Runtime,
    session: WeakEntity<OpenUiSession>,
}

impl Builder<'_> {
    /// A two-way prop's value (lang-core `resolveStateField`): its `$variable`, else the field stored under its name,
    /// else its literal.
    fn bound(&self, element: &Element, prop: &str) -> Option<Value> {
        match element.props.get(prop) {
            Some(Value::Assign(a)) => self.runtime.variable(&a.target).cloned(),
            raw => self
                .runtime
                .field(None, &field_name(element, prop))
                .filter(|v| !v.is_nullish())
                .or_else(|| raw.cloned()),
        }
    }

    fn node(&self, element: &Rc<Element>, id: &str) -> Node {
        let info = self.runtime.library().component_info(&element.type_name).cloned().unwrap_or_default();
        let (bound, actions) = (info.bound, info.actions);
        // Inputs that take validation rules check their first two-way prop.
        let checked = info.rules.then(|| bound.first().cloned()).flatten();
        let mut props = Map::new();
        let mut slots: Vec<(String, Vec<Node>)> = Vec::new();
        for (key, value) in element.props.iter() {
            let mut kids = Vec::new();
            let json = if bound.contains(key) {
                self.bound(element, key).map(|v| self.json(&v, &format!("{id}/{key}"), &mut kids))
            } else if (actions.contains(key) && !value.is_nullish()) || is_action(value) {
                Some(action_marker())
            } else {
                Some(self.json(value, &format!("{id}/{key}"), &mut kids))
            };
            if let Some(json) = json.filter(|j| !(j.is_null() && matches!(value, Value::Undefined))) {
                props.insert(key.clone(), json);
            }
            if !kids.is_empty() {
                slots.push((key.clone(), kids));
            }
        }
        // A two-way prop the model left out still reads what the user set.
        for key in &bound {
            if !props.contains_key(key)
                && let Some(v) = self.bound(element, key)
            {
                let mut kids = Vec::new();
                props.insert(key.clone(), self.json(&v, &format!("{id}/{key}"), &mut kids));
            }
        }
        let checks = checked
            .as_ref()
            .filter(|prop| self.runtime.is_touched(&field_name(element, prop)))
            .and_then(|prop| {
                let rules = parse_structured_rules(element.props.get("rules").unwrap_or(&Value::Undefined));
                validate(&self.bound(element, prop).unwrap_or(Value::Null), &rules)
            })
            .map(|message| vec![json!({ "valid": false, "message": message, "severity": "error" })])
            .unwrap_or_default();
        let binding = Binding { session: self.session.clone(), element: element.clone(), bound, actions, checked };
        Node {
            key: SharedString::from(id.to_owned()),
            id: id.to_owned(),
            component: element.type_name.clone(),
            scope: Scope::root(),
            resolved: Resolved { props: props.clone(), checks, ..Resolved::default() },
            raw: props,
            slots,
            missing: false,
            source: Some(NodeSource(Rc::new(binding))),
        }
    }

    /// A value as the views read it: data as JSON, elements as child ids (their nodes go to `kids`), actions as a
    /// marker.
    fn json(&self, value: &Value, path: &str, kids: &mut Vec<Node>) -> Json {
        match value {
            Value::Undefined | Value::Null | Value::Ast(_) => Json::Null,
            Value::Bool(b) => Json::Bool(*b),
            Value::Num(n) => json_number(*n),
            Value::Str(s) => Json::String(s.to_string()),
            Value::Arr(items) => {
                Json::Array(items.iter().enumerate().map(|(i, v)| self.json(v, &format!("{path}.{i}"), kids)).collect())
            }
            Value::Obj(obj) => Json::Object(
                obj.iter()
                    .filter(|(_, v)| !matches!(v, Value::Undefined))
                    .map(|(k, v)| (k.clone(), self.json(v, &format!("{path}.{k}"), kids)))
                    .collect(),
            ),
            Value::Plan(_) => action_marker(),
            Value::Element(el) => {
                kids.push(self.node(el, path));
                Json::String(path.to_owned())
            }
            Value::Assign(a) => self.runtime.variable(&a.target).map_or(Json::Null, Value::to_json),
        }
    }
}

/// Draws a session's tree: what the surface asks for each frame, built again only when the runtime changed.
struct Tree {
    session: Entity<OpenUiSession>,
    built: RefCell<Option<(u64, Option<Rc<Node>>)>>,
}

impl Tree {
    fn new(session: Entity<OpenUiSession>) -> Tree {
        Tree { session, built: RefCell::new(None) }
    }
}

impl SurfaceTree for Tree {
    fn root(&self, cx: &App) -> Option<Rc<Node>> {
        let session = self.session.read(cx);
        let revision = session.runtime.revision();
        if let Some((built, root)) = &*self.built.borrow()
            && *built == revision
        {
            return root.clone();
        }
        let builder = Builder { runtime: &session.runtime, session: self.session.downgrade() };
        let root = session.runtime.root().map(|root| Rc::new(builder.node(root, "root")));
        *self.built.borrow_mut() = Some((revision, root.clone()));
        root
    }
}

/// Builds the node tree of `session`'s current root (for tests and hosts that draw nodes themselves).
pub fn tree(session: &Entity<OpenUiSession>, cx: &App) -> Option<Rc<Node>> {
    Tree::new(session.clone()).root(cx)
}

/// Draws a session's message with HorizonUI: the same renderers as [`A2uiSurface`], fed by OpenUI elements.
pub struct OpenUiSurface {
    session: Entity<OpenUiSession>,
    surface: Entity<A2uiSurface>,
    _observe: Subscription,
}

impl OpenUiSurface {
    pub fn new(session: Entity<OpenUiSession>, cx: &mut Context<Self>) -> Self {
        let tree = Rc::new(Tree::new(session.clone()));
        let surface = cx.new(|cx| A2uiSurface::with_tree("openui", tree, cx));
        let observe = cx.observe(&session, |this, _, cx| {
            this.surface.update(cx, |_, cx| cx.notify());
            cx.notify();
        });
        OpenUiSurface { session, surface, _observe: observe }
    }

    pub fn session(&self) -> &Entity<OpenUiSession> {
        &self.session
    }

    /// The A2UI surface view that draws the nodes (its widgets and view state).
    pub fn surface(&self) -> &Entity<A2uiSurface> {
        &self.surface
    }
}

impl Render for OpenUiSurface {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // The A2UI surface's own root is the layout root: another flex column around it would double Taffy's work on
        // every frame (nested stretch columns).
        self.surface.clone()
    }
}
