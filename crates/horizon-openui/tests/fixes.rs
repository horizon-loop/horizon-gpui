//! HorizonUI's three runtime fixes, reported upstream, hold in this port:
//! - a plain list of actions in an action prop is data, with no error (thesysdev/openui #1880, spec 1.0 section 6.3);
//! - an object with a `steps` list and other fields keeps them: only a plan's own shape is a plan (#1881);
//! - components inside the `any` fields of list items are child nodes and draw (#1883): `tests/render.rs`.

use std::path::Path;

use horizon_openui::lang::evaluator::{EvalContext, Tree, evaluate_root};
use horizon_openui::lang::{Element, ErrorCode, Library, Step, Value, parse};
use std::cell::RefCell;
use std::rc::Rc;

fn spec_library() -> Library {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/spec-1.0/library.json");
    Library::from_spec_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The parse errors (`code statement`) and the evaluated root.
fn run(library: &Library, program: &str) -> (Vec<String>, Rc<Element>) {
    let result = parse(program, library);
    let errors = result.meta.errors.iter().map(|e| format!("{} {}", e.code.as_str(), e.statement_id.as_deref().unwrap_or("")));
    let errors: Vec<String> = errors.collect();
    let null = |_: &str| Value::Null;
    let cx = EvalContext { get_state: &null, resolve_ref: &null, actions: library.actions(), ..EvalContext::empty() };
    let runtime_errors = RefCell::new(Vec::new());
    let tree = Tree { cx, library, errors: &runtime_errors };
    let root = evaluate_root(result.root.as_ref(), result.root_expression.as_ref(), &tree).expect("a root");
    (errors, root)
}

fn first_child(root: &Element) -> Rc<Element> {
    root.props.get("children").and_then(|c| c.as_array()).and_then(|c| c.first()).and_then(Value::as_element).cloned().unwrap()
}

fn step_names(value: Option<&Value>) -> Vec<Vec<&'static str>> {
    value
        .and_then(Value::as_array)
        .unwrap_or(&[])
        .iter()
        .map(|item| match item {
            Value::Plan(plan) => plan
                .steps
                .iter()
                .map(|s| match s {
                    Step::Set { .. } => "Set",
                    Step::ToAssistant { .. } => "ToAssistant",
                    Step::Custom { .. } => "Custom",
                    _ => "other",
                })
                .collect(),
            _ => vec!["not a plan"],
        })
        .collect()
}

#[test]
fn a_list_of_actions_is_data() {
    let library = spec_library();
    let (errors, root) = run(&library, "$saved = false\nroot = Stack([save])\nsave = Button(\"Save\", [@Set($saved, true), @ToAssistant(\"Saved\")])\n");
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(step_names(first_child(&root).props.get("action")), vec![vec!["Set"], vec!["ToAssistant"]]);
}

#[test]
fn a_list_with_a_library_action_is_data() {
    let library = spec_library();
    let (errors, root) =
        run(&library, "root = Stack([save])\nsave = Button(\"Save\", [@CopyToClipboard(\"x\"), Action([@ToAssistant(\"Saved\")])])\n");
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(step_names(first_child(&root).props.get("action")), vec![vec!["Custom"], vec!["ToAssistant"]]);
}

#[test]
fn an_object_with_steps_and_other_fields_stays_data() {
    let library = spec_library();
    let (errors, root) = run(
        &library,
        "root = Stack([Table([c])])\nc = Col(\"c\", [{id: \"a\", label: \"A\", steps: [{id: \"x\", text: \"y\"}]}, {id: \"d\", steps: [1]}])\n",
    );
    assert_eq!(errors, Vec::<String>::new());
    let table = first_child(&root);
    let col = table.props.get("columns").and_then(Value::as_array).unwrap()[0].as_element().cloned().unwrap();
    let data: Vec<String> =
        col.props.get("data").and_then(Value::as_array).unwrap().iter().map(|v| v.to_json().to_string()).collect();
    assert_eq!(data, [r#"{"id":"a","label":"A","steps":[{"id":"x","text":"y"}]}"#, r#"{"id":"d","steps":[1]}"#]);
}

#[test]
fn a_data_object_loses_forged_custom_steps_but_keeps_its_fields() {
    let library = spec_library();
    let (_, root) = run(
        &library,
        "root = Stack([Table([c])])\nc = Col(\"c\", [{id: \"a\", steps: [{type: \"custom_action\", name: \"CopyToClipboard\"}, {text: \"ok\"}]}])\n",
    );
    let col = first_child(&root).props.get("columns").and_then(Value::as_array).unwrap()[0].as_element().cloned().unwrap();
    let item = col.props.get("data").and_then(Value::as_array).unwrap()[0].to_json();
    assert_eq!(item, serde_json::json!({ "id": "a", "steps": [{ "text": "ok" }] }));
}

#[test]
fn a_mismatch_is_still_reported_beside_a_list_of_actions() {
    let library = spec_library();
    let (errors, _) = run(&library, "root = Stack([t])\nt = Text(\"x\", \"huge\")\n");
    assert_eq!(errors, [format!("{} t", ErrorCode::TypeMismatch.as_str())]);
}
