//! The GPUI side with HorizonUI's library: the node tree the renderers draw, two-way props and actions through the
//! session, and components inside list items as child nodes (thesysdev/openui #1883): Tabs and Accordion items and
//! Blueprint flows draw.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AppContext, Entity, IntoElement, ParentElement, Render, Styled, TestAppContext, VisualTestContext, div};
use horizon_a2ui::render::Node;
use horizon_core::{Theme, ThemeName, ThemeOptions};
use horizon_openui::render::tree;
use horizon_openui::lang::Value;
use horizon_openui::{ActionEvent, OpenUiHost, OpenUiSession, OpenUiSurface};
use serde_json::json;

#[derive(Default)]
struct Events(RefCell<Vec<ActionEvent>>);

impl OpenUiHost for Events {
    fn action(&self, event: ActionEvent, _: &mut gpui::App) {
        self.0.borrow_mut().push(event);
    }
}

struct Host {
    surface: Entity<OpenUiSurface>,
}

impl Render for Host {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().w(gpui::px(760.)).child(self.surface.clone())
    }
}

const PROGRAM: &str = r#"root = Column([tabs, acc, bp, name, go, list])
tabs = Tabs([{title: "One", child: Text("first")}, {title: "Two", child: Column([Text("second")])}])
acc = Accordion([{value: "a", title: "A", content: Text("inside a")}, {value: "b", title: "B", content: Text("inside b")}], "single")
bp = Blueprint("Flow", [{id: "x", label: "X"}, {id: "y", label: "Y"}], [{from: "x", to: "y"}], null, [{id: "f", label: "F", steps: [{from: "x", to: "y", text: "go"}]}])
name = TextField($name, "Name", null, null, null, null, null, null, null, {minLength: 3})
go = Button(@ToAssistant("Hi"), null, null, "Go")
list = Button([@Set($name, "Grace"), @ToAssistant("Set")], null, null, "List")
$name = "Ada""#;

fn setup(cx: &mut TestAppContext) -> (Entity<OpenUiSession>, Rc<Events>, &mut VisualTestContext) {
    cx.update(|cx| {
        cx.set_global(Theme::new(ThemeOptions::new(ThemeName::Light).reduced_motion(true)));
        gpui_base::init(cx);
    });
    let events = Rc::new(Events::default());
    let host = events.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let session = cx.new(|_| OpenUiSession::new(horizon_openui::library()).with_host(host));
        session.update(cx, |session, cx| session.update(PROGRAM, false, cx));
        Host { surface: cx.new(|cx| OpenUiSurface::new(session, cx)) }
    });
    cx.run_until_parked();
    let session = cx.read(|cx| view.read(cx).surface.read(cx).session().clone());
    (session, events, cx)
}

fn root(session: &Entity<OpenUiSession>, cx: &mut VisualTestContext) -> Rc<Node> {
    cx.read(|cx| tree(session, cx)).expect("a root")
}

fn child(root: &Node, statement: usize) -> &Node {
    &root.slot("children")[statement]
}

#[gpui::test]
fn list_item_components_are_child_nodes(cx: &mut TestAppContext) {
    let (session, _, cx) = setup(cx);
    let root = root(&session, cx);
    let tabs = child(&root, 0);
    assert_eq!(tabs.component, "Tabs");
    let panels: Vec<(&str, &str)> = tabs.slot("tabs").iter().map(|n| (n.id.as_str(), n.component.as_str())).collect();
    assert_eq!(panels, [("root/children.0/tabs.0.child", "Text"), ("root/children.0/tabs.1.child", "Column")]);
    assert_eq!(tabs.get("tabs").unwrap()[1]["child"], json!("root/children.0/tabs.1.child"));
    assert_eq!(tabs.slot("tabs")[1].slot("children")[0].text("text").as_ref(), "second");

    let accordion = child(&root, 1);
    let contents = accordion.slot("items");
    assert_eq!(contents.len(), 2);
    assert_eq!(accordion.get("items").unwrap()[1]["content"], json!(contents[1].id));
    assert_eq!(contents[1].text("text").as_ref(), "inside b");

    let blueprint = child(&root, 2);
    assert_eq!(
        blueprint.get("flows").unwrap(),
        &json!([{ "id": "f", "label": "F", "steps": [{ "from": "x", "to": "y", "text": "go" }] }]),
        "a flow keeps its id and label beside its steps"
    );
}

#[gpui::test]
fn two_way_props_write_the_state_and_validate(cx: &mut TestAppContext) {
    let (session, _, cx) = setup(cx);
    let field = child(&root(&session, cx), 3).clone();
    assert!(field.is_bound("value"));
    assert_eq!(field.str("value"), Some("Ada"));
    let source = field.source.clone().unwrap();
    cx.update(|window, cx| source.0.write("value", json!("Al"), window, cx));
    cx.run_until_parked();
    let state = cx.read(|cx| session.read(cx).runtime().state().clone());
    assert_eq!(state.get("$name"), Some(&Value::from("Al")));
    let field = child(&root(&session, cx), 3).clone();
    assert_eq!(field.str("value"), Some("Al"));
    assert_eq!(field.resolved.messages(), ["Must be at least 3 characters"], "the touched field shows its first failing rule");
}

#[gpui::test]
fn actions_reach_the_host(cx: &mut TestAppContext) {
    let (session, events, cx) = setup(cx);
    let root = root(&session, cx);
    let go = child(&root, 4).clone();
    assert!(go.has_action("action"));
    let source = go.source.clone().unwrap();
    cx.update(|window, cx| source.0.run("action", serde_json::Value::Null, window, cx));
    // A plain list of actions is data the Button receives: a press sends its label, as the web's trigger does.
    let list = child(&root, 5).clone();
    let source = list.source.clone().unwrap();
    cx.update(|window, cx| source.0.run("action", json!({ "row": 1 }), window, cx));
    cx.run_until_parked();
    let got: Vec<(String, String)> =
        events.0.borrow().iter().map(|e| (e.kind.clone(), e.human_friendly_message.clone())).collect();
    assert_eq!(
        got,
        [
            ("continue_conversation".to_owned(), "Hi".to_owned()),
            ("continue_conversation".to_owned(), r#"Button.action {"row":1}"#.to_owned())
        ]
    );
}

#[gpui::test]
fn a_streamed_message_draws_as_it_arrives(cx: &mut TestAppContext) {
    let (session, _, cx) = setup(cx);
    session.update(cx, |session, cx| {
        session.update("root = Column([a, b])\na = Text(\"one\")\nb = Text(\"tw", true, cx);
    });
    cx.run_until_parked();
    let texts: Vec<String> = root(&session, cx).slot("children").iter().map(|n| n.text("text").to_string()).collect();
    assert_eq!(texts, ["one", "tw"]);
    session.update(cx, |session, cx| session.update("root = Column([a, b])\na = Text(\"one\")\nb = Text(\"two\")", false, cx));
    cx.run_until_parked();
    let texts: Vec<String> = root(&session, cx).slot("children").iter().map(|n| n.text("text").to_string()).collect();
    assert_eq!(texts, ["one", "two"]);
}
