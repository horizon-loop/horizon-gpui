//! HorizonUI's shared OpenUI suite (`fixtures/`, a copy of horizon-ui's `openui/`), run as OpenUI's Appendix B
//! runner runs it (spec-1.0/README.md), ported from lang-core's reference runner
//! (`packages/lang-core/src/__tests__/conformance.test.ts` at `@openuidev/lang-core@1.3.0`):
//! 1. OpenUI's own spec 1.0 cases at program level, and their `interactions.json` through [`Runtime`];
//! 2. HorizonUI's fixtures, whole and streamed, give lang-core's `expected.json` with `library.json`;
//! 3. the copy matches `../horizon-ui/openui` when that checkout sits beside this repo.
//!
//! A case listed in `KNOWN_FAILURES` must still fail; one that passes fails the run (drop it from the list).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use horizon_openui::lang::evaluator::{EvalContext, Tree, evaluate, evaluate_root};
use horizon_openui::lang::queries::ToolFailure;
use horizon_openui::lang::{
    Element, Library, OpenUiError, ParseResult, Step, Store, StreamParser, Value, merge_statements, parse,
    parse_structured_rules, to_openui, validate,
};
use horizon_openui::runtime::Runtime;
use serde_json::{Value as Json, json};

/// Cases this port fails (`<suite> <case id>`) and why. None: every case passes.
const KNOWN_FAILURES: &[(&str, &str)] = &[];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}"))
}

/// Case folders under `root`: `<area>/<case>` → file name → text.
fn cases(root: &Path) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for area in std::fs::read_dir(root).unwrap() {
        let area = area.unwrap().path();
        if !area.is_dir() {
            continue;
        }
        for case in std::fs::read_dir(&area).unwrap() {
            let case = case.unwrap().path();
            if !case.is_dir() {
                continue;
            }
            let id = format!("{}/{}", area.file_name().unwrap().to_str().unwrap(), case.file_name().unwrap().to_str().unwrap());
            let files = std::fs::read_dir(&case)
                .unwrap()
                .map(|f| f.unwrap().path())
                .map(|f| (f.file_name().unwrap().to_str().unwrap().to_owned(), read(&f)))
                .collect();
            out.insert(id, files);
        }
    }
    out
}

fn spec_library() -> Library {
    Library::from_spec_str(&read(&fixtures().join("spec-1.0/library.json"))).unwrap().with_function("Upper", |args| {
        let text = args.get("text").filter(|v| !v.is_nullish()).map(Value::js_string).unwrap_or_default();
        Ok(Value::from(text.to_uppercase()))
    })
}

fn horizon_library() -> Library {
    Library::from_spec_str(&read(&fixtures().join("library.json"))).unwrap()
}

// ---- Comparison: JSON where key order does not count and `5` equals `5.0` ----

fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(x), Json::Number(y)) => x.as_f64() == y.as_f64(),
        (Json::Array(x), Json::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// Each expected entry claims its own actual entry that agrees on the keys it lists (missing reads as null);
/// entries listing more keys go first.
fn claims(expected: &[Json], actual: &[Json]) -> bool {
    let mut pool: Vec<&Json> = actual.iter().collect();
    let mut wanted: Vec<&Json> = expected.iter().collect();
    wanted.sort_by_key(|e| std::cmp::Reverse(e.as_object().map_or(0, |o| o.len())));
    wanted.into_iter().all(|e| {
        let Some(e) = e.as_object() else { return false };
        let at = pool.iter().position(|a| e.iter().all(|(k, v)| same(v, a.get(k).unwrap_or(&Json::Null))));
        at.map(|i| pool.remove(i)).is_some()
    })
}

fn as_set(v: &Json) -> Vec<String> {
    let mut items: Vec<String> = v.as_array().map(|a| a.iter().map(Json::to_string).collect()).unwrap_or_default();
    items.sort();
    items.dedup();
    items
}

// ---- Summary (README, "How the tree is summarized") ----

struct Runner {
    library: Library,
}

struct Evaluated {
    tree: Option<Rc<Element>>,
    canon: BTreeMap<&'static str, Json>,
}

impl Runner {
    fn action_params(&self, name: &str) -> Option<Vec<String>> {
        self.library.action_params(name)
    }

    fn summarize(&self, v: &Value, ev: &dyn Fn(&horizon_openui::lang::Ast) -> Value) -> Json {
        match v {
            Value::Undefined | Value::Null => Json::Null,
            Value::Element(el) => {
                let props: serde_json::Map<String, Json> = el
                    .props
                    .iter()
                    .map(|(k, pv)| (k.clone(), self.summarize(pv, ev)))
                    .filter(|(_, s)| !s.is_null())
                    .collect();
                json!({ "type": el.type_name, "props": props })
            }
            Value::Plan(plan) => {
                json!({ "actions": plan.steps.iter().map(|s| self.summarize_step(s, ev)).collect::<Vec<_>>() })
            }
            Value::Assign(a) => json!({ "$binding": a.target }),
            Value::Arr(items) => Json::Array(items.iter().map(|x| self.summarize(x, ev)).collect()),
            Value::Obj(obj) => {
                if let Some(Value::Arr(steps)) = obj.get("steps") {
                    return json!({ "actions": steps.iter().map(|s| self.summarize_data_step(s, ev)).collect::<Vec<_>>() });
                }
                Json::Object(obj.iter().map(|(k, pv)| (k.clone(), self.summarize(pv, ev))).collect())
            }
            Value::Ast(ast) => self.summarize(&Value::from_json(&ast.to_json()), ev),
            other => other.to_json(),
        }
    }

    fn summarize_step(&self, s: &Step, ev: &dyn Fn(&horizon_openui::lang::Ast) -> Value) -> Json {
        match s {
            Step::ToAssistant { message, context } => match context {
                Some(c) if !c.is_nullish() => json!({ "action": "ToAssistant", "args": [message, c.to_json()] }),
                _ => json!({ "action": "ToAssistant", "args": [message] }),
            },
            Step::OpenUrl { url } => json!({ "action": "OpenUrl", "args": [url] }),
            Step::Set { target, value } => json!({ "action": "Set", "args": [target, ev(value).to_json()] }),
            Step::Reset { targets } => json!({ "action": "Reset", "args": targets }),
            Step::Run { statement_id, .. } => json!({ "action": "Run", "args": [statement_id] }),
            Step::Custom { name, params } => {
                let keys = self.action_params(name).unwrap_or_else(|| params.keys().cloned().collect());
                let args: Vec<Json> =
                    keys.iter().map(|k| self.summarize(params.get(k).unwrap_or(&Value::Undefined), ev)).collect();
                json!({ "action": name, "args": args })
            }
            Step::Data(d) => self.summarize_data_step(d, ev),
        }
    }

    /// lang-core's `summarizeAction` on a step read as data (a data object's `steps` item).
    fn summarize_data_step(&self, s: &Value, ev: &dyn Fn(&horizon_openui::lang::Ast) -> Value) -> Json {
        let field = |k: &str| s.get(k);
        match field("type").as_str() {
            Some("continue_conversation") => {
                if field("context").is_nullish() {
                    json!({ "action": "ToAssistant", "args": [field("message").to_json()] })
                } else {
                    json!({ "action": "ToAssistant", "args": [field("message").to_json(), field("context").to_json()] })
                }
            }
            Some("open_url") => json!({ "action": "OpenUrl", "args": [field("url").to_json()] }),
            Some("set") => {
                let value = match field("valueAST") {
                    Value::Ast(a) => ev(&a).to_json(),
                    _ => Json::Null,
                };
                json!({ "action": "Set", "args": [field("target").to_json(), value] })
            }
            Some("reset") => json!({ "action": "Reset", "args": field("targets").to_json() }),
            Some("run") => json!({ "action": "Run", "args": [field("statementId").to_json()] }),
            _ => {
                let params = field("params");
                let name = field("name");
                let keys = name
                    .as_str()
                    .and_then(|n| self.action_params(n))
                    .unwrap_or_else(|| params.as_obj().map(|p| p.keys().cloned().collect()).unwrap_or_default());
                let args: Vec<Json> = keys.iter().map(|k| self.summarize(&params.get(k), ev)).collect();
                let mut out = json!({ "args": args });
                if !matches!(name, Value::Undefined) {
                    out["action"] = name.to_json();
                }
                out
            }
        }
    }

    /// The canonical result at stream end: no query has returned, a query reads its defaults, a mutation is idle.
    fn evaluate(&self, result: &ParseResult) -> Evaluated {
        let mut store = Store::default();
        store.initialize(&result.state, &horizon_openui::lang::Obj::new());
        let get = |name: &str| store.get(name).cloned().filter(|v| !v.is_nullish()).unwrap_or(Value::Null);
        let cx_cell: RefCell<Option<EvalContext>> = RefCell::new(None);
        let resolve = |name: &str| -> Value {
            if let Some(q) = result.queries.iter().find(|q| q.statement_id == name) {
                return match &q.defaults {
                    Some(d) => evaluate(d, cx_cell.borrow().as_ref().unwrap(), None),
                    None => Value::Null,
                };
            }
            if result.mutations.iter().any(|m| m.statement_id == name) {
                return Value::from_json(&json!({ "status": "idle", "data": null, "error": null }));
            }
            Value::Null
        };
        let cx = EvalContext {
            get_state: &get,
            resolve_ref: &resolve,
            extra_scope: None,
            functions: Some(self.library.functions()),
            actions: self.library.actions(),
            report_error: None,
        };
        // A query default is evaluated with references reading null.
        *cx_cell.borrow_mut() = Some(EvalContext {
            get_state: &get,
            resolve_ref: &|_| Value::Null,
            extra_scope: None,
            functions: Some(self.library.functions()),
            actions: self.library.actions(),
            report_error: None,
        });
        let errors = RefCell::new(Vec::new());
        let tree_cx = Tree { cx, library: &self.library, errors: &errors };
        let tree = evaluate_root(result.root.as_ref(), result.root_expression.as_ref(), &tree_cx);
        let ev = |ast: &horizon_openui::lang::Ast| evaluate(ast, &cx, None);
        let root = tree.as_ref().map_or(Json::Null, |t| self.summarize(&Value::Element(t.clone()), &ev));
        let all: Vec<OpenUiError> = result.meta.errors.iter().cloned().chain(errors.into_inner()).collect();
        let text = |s: &Option<String>| s.clone().map_or(Json::Null, Json::String);
        let mut canon = BTreeMap::new();
        canon.insert("root", root);
        canon.insert(
            "errors",
            Json::Array(all.iter().map(|e| json!({ "code": e.code.as_str(), "statementId": text(&e.statement_id) })).collect()),
        );
        canon.insert(
            "errorObjects",
            Json::Array(
                all.iter()
                    .map(|e| {
                        json!({
                            "source": e.source.as_str(), "code": e.code.as_str(), "statementId": text(&e.statement_id),
                            "component": text(&e.component), "path": text(&e.path.clone().filter(|p| !p.is_empty())),
                        })
                    })
                    .collect(),
            ),
        );
        canon.insert("unresolved", json!(result.meta.unresolved));
        canon.insert("orphans", json!(result.meta.orphaned));
        canon.insert("incomplete", json!(result.meta.incomplete));
        canon.insert("state", result.state.to_json());
        Evaluated { tree, canon }
    }

    fn check(&self, id: &str, expected: &Json, result: &ParseResult, statements: Option<Vec<String>>) -> Vec<String> {
        let evaluated = self.evaluate(result);
        let mut actual = evaluated.canon;
        if let Some(statements) = statements {
            actual.insert("statements", json!(statements));
        }
        let mut diffs = Vec::new();
        for key in ["root", "errors", "unresolved", "orphans", "incomplete", "state", "statements", "errorObjects"] {
            let want = expected.get(key);
            if want.is_none() && matches!(key, "state" | "statements" | "errorObjects") {
                continue;
            }
            let want = want.cloned().unwrap_or(Json::Null);
            let got = actual.get(key).cloned().unwrap_or(Json::Null);
            let ok = match key {
                "errors" => {
                    let (w, g) = (want.as_array().cloned().unwrap_or_default(), got.as_array().cloned().unwrap_or_default());
                    w.len() == g.len() && claims(&w, &g)
                }
                "errorObjects" => claims(want.as_array().unwrap_or(&Vec::new()), got.as_array().unwrap_or(&Vec::new())),
                "unresolved" | "orphans" => as_set(&want) == as_set(&got),
                _ => same(&want, &got),
            };
            if !ok {
                diffs.push(format!("{key}: expected {want}, got {got}"));
            }
        }
        if id.contains("-roundtrip-")
            && let Some(tree) = &evaluated.tree
        {
            let text = to_openui(tree, self.library.catalog());
            let again = self.evaluate(&parse(&text, &self.library)).canon["root"].clone();
            if !same(&again, expected.get("root").unwrap_or(&Json::Null)) {
                diffs.push(format!("roundtrip: {text:?} parses to {again}"));
            }
        }
        diffs
    }

    fn run(&self, id: &str, files: &BTreeMap<String, String>) -> Vec<String> {
        let expected: Json = serde_json::from_str(&files["expected.json"]).unwrap();
        if let Some(chunks) = files.get("chunks.json") {
            let chunks: Vec<String> = serde_json::from_str(chunks).unwrap();
            let mut stream = StreamParser::new(self.library.clone());
            let mut last = None;
            for (i, chunk) in chunks.iter().enumerate() {
                last = Some(stream.push(chunk, i == chunks.len() - 1));
            }
            let streamed = last.unwrap_or_else(|| stream.result(true));
            let mut diffs: Vec<String> =
                self.check(id, &expected, &streamed, None).into_iter().map(|d| format!("streamed {d}")).collect();
            diffs.extend(
                self.check(id, &expected, &parse(&chunks.concat(), &self.library), None)
                    .into_iter()
                    .map(|d| format!("batch {d}")),
            );
            return diffs;
        }
        let input = &files["input.oui"];
        let Some(patch) = files.get("patch.oui") else { return self.check(id, &expected, &parse(input, &self.library), None) };
        let merged = merge_statements(input, patch);
        let statements = merged.split('\n').filter_map(statement_name).collect();
        self.check(id, &expected, &parse(&merged, &self.library), Some(statements))
    }
}

/// `^(\$?\w+)\s*=(?!=)`.
fn statement_name(line: &str) -> Option<String> {
    let name_len = line
        .char_indices()
        .find(|(i, c)| !(c.is_ascii_alphanumeric() || *c == '_' || (*i == 0 && *c == '$')))
        .map_or(line.len(), |(i, _)| i);
    let name = &line[..name_len];
    if name.is_empty() || name == "$" {
        return None;
    }
    let rest = line[name_len..].trim_start();
    (rest.starts_with('=') && !rest.starts_with("==")).then(|| name.to_owned())
}

fn run_validation(text: &str) -> Vec<String> {
    let spec: Json = serde_json::from_str(text).unwrap();
    let mut diffs = Vec::new();
    for (i, case) in spec["cases"].as_array().unwrap().iter().enumerate() {
        let rules = Value::from_json(&case["rules"]);
        let value = Value::from_json(&case["value"]);
        let error = validate(&value, &parse_structured_rules(&rules));
        if error.is_none() != case["valid"].as_bool().unwrap() {
            diffs.push(format!("case {i} {} {}: got {error:?}", case["rules"], case["value"]));
        }
    }
    diffs
}

/// Fails on a case that differs (unless known), on a known failure that passes, and on one that matches no case.
fn report(suite: &str, results: &BTreeMap<String, Vec<String>>) {
    let mut problems = Vec::new();
    for (id, diffs) in results {
        let known = KNOWN_FAILURES.iter().find(|(k, _)| *k == format!("{suite} {id}"));
        match (known, diffs.is_empty()) {
            (Some((_, why)), true) => problems.push(format!("{id} passes now: drop it from KNOWN_FAILURES ({why})")),
            (None, false) => problems.push(format!("{id}\n  {}", diffs.join("\n  "))),
            _ => {}
        }
    }
    for (key, _) in KNOWN_FAILURES {
        if let Some(id) = key.strip_prefix(&format!("{suite} "))
            && !results.contains_key(id)
        {
            problems.push(format!("known failure {key} matches no case"));
        }
    }
    eprintln!("openui {suite}: {}/{} cases pass", results.values().filter(|d| d.is_empty()).count(), results.len());
    assert!(problems.is_empty(), "{suite}:\n{}", problems.join("\n"));
}

#[test]
fn upstream_pin_is_lang_core_1_3() {
    let upstream: Json = serde_json::from_str(&read(&fixtures().join("UPSTREAM.json"))).unwrap();
    assert_eq!(upstream["langCore"], "1.3.0");
    assert_eq!(upstream["spec"]["version"], "1.0");
    assert_eq!(read(&fixtures().join("library.json")), read(&fixtures().join("fixtures/library.json")));
    let library = horizon_library();
    assert_eq!(library.component_names().len(), 67);
    assert_eq!(library.root(), Some("Column"));
}

#[test]
fn spec_conformance_program_cases() {
    let runner = Runner { library: spec_library() };
    let all = cases(&fixtures().join("spec-1.0"));
    assert_eq!(all.len(), 59);
    assert_eq!(all.values().filter(|f| f.contains_key("interactions.json")).count(), 12);
    let results = all
        .iter()
        .map(|(id, files)| {
            let diffs = match files.get("validation.json") {
                Some(v) => run_validation(v),
                None => runner.run(id, files),
            };
            (id.clone(), diffs)
        })
        .collect();
    report("spec-1.0", &results);
}

#[test]
fn horizon_fixtures_match_lang_core() {
    let runner = Runner { library: horizon_library() };
    let all = cases(&fixtures().join("fixtures"));
    assert_eq!(all.keys().filter(|k| k.starts_with("program/")).count(), 9);
    assert_eq!(all.keys().filter(|k| k.starts_with("streaming/")).count(), 27);
    let results = all.iter().map(|(id, files)| (id.clone(), runner.run(id, files))).collect();
    report("fixtures", &results);
}

/// Fails when the copy drifts from horizon-ui's `openui/` (skipped without that checkout beside this repo).
#[test]
fn fixtures_match_horizon_ui() {
    let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../horizon-ui/openui");
    if !web.exists() {
        eprintln!("horizon-ui checkout not found beside horizon-gpui; drift check skipped");
        return;
    }
    fn files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                files(root, &path, out);
            } else {
                out.push(path.strip_prefix(root).unwrap().to_owned());
            }
        }
    }
    let (mut ours, mut theirs) = (Vec::new(), Vec::new());
    files(&fixtures(), &fixtures(), &mut ours);
    files(&web, &web, &mut theirs);
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs, "file list");
    for path in ours {
        assert_eq!(read(&fixtures().join(&path)), read(&web.join(&path)), "{path:?}");
    }
}

// ---- Interactions (README, "Action and form cases"), through the runtime ----

/// The Buttons and Inputs drawn, by statement id, with the enclosing Form's name.
#[derive(Default)]
struct Drawn {
    buttons: BTreeMap<String, (Rc<Element>, Option<String>)>,
    inputs: BTreeMap<String, (Rc<Element>, Option<String>)>,
}

impl Drawn {
    fn walk(&mut self, value: &Value, form: Option<&str>) {
        match value {
            Value::Element(el) => {
                if let Some(id) = &el.statement_id {
                    match el.type_name.as_str() {
                        "Button" => {
                            self.buttons.insert(id.clone(), (el.clone(), form.map(str::to_owned)));
                        }
                        "Input" => {
                            self.inputs.insert(id.clone(), (el.clone(), form.map(str::to_owned)));
                        }
                        _ => {}
                    }
                }
                let inner = if el.type_name == "Form" {
                    el.props.get("name").map(Value::js_string)
                } else {
                    form.map(str::to_owned)
                };
                for v in el.props.values() {
                    self.walk(v, inner.as_deref());
                }
            }
            Value::Arr(items) => items.iter().for_each(|v| self.walk(v, form)),
            Value::Obj(obj) => obj.values().for_each(|v| self.walk(v, form)),
            _ => {}
        }
    }
}

/// Runs the tool calls the runtime asks for until none is left; each answers with the tool's last result.
fn settle(runtime: &mut Runtime, tools: &BTreeMap<String, Json>, calls: &mut Vec<Json>) {
    for _ in 0..20 {
        let pending = runtime.take_calls();
        if pending.is_empty() {
            return;
        }
        for call in pending {
            let outcome = match tools.get(&call.tool) {
                Some(result) => {
                    calls.push(json!({ "tool": call.tool, "args": call.args.to_json() }));
                    Ok(Value::from_json(result))
                }
                None => Err(ToolFailure::NotFound { available: tools.keys().cloned().collect() }),
            };
            runtime.complete_call(call.id, outcome);
        }
    }
}

fn run_interactions(library: &Library, program: &str, spec: &Json) -> Vec<String> {
    let steps = spec["interactions"].as_array().unwrap();
    let expected = &spec["expected"];
    let mut tools: BTreeMap<String, Json> = BTreeMap::new();
    let mut i = 0;
    // Tool steps before the first user step apply before the program mounts.
    while i < steps.len() && steps[i].get("tool").is_some() {
        tools.insert(steps[i]["tool"].as_str().unwrap().to_owned(), steps[i]["result"].clone());
        i += 1;
    }
    let mut runtime = Runtime::new(library.clone(), true);
    runtime.update(program, false);
    let mut calls = Vec::new();
    settle(&mut runtime, &tools, &mut calls);
    let mut diffs = Vec::new();
    for step in &steps[i..] {
        if let Some(tool) = step.get("tool").and_then(Json::as_str) {
            tools.insert(tool.to_owned(), step["result"].clone());
            continue;
        }
        let mut drawn = Drawn::default();
        if let Some(root) = runtime.root() {
            drawn.walk(&Value::Element(root.clone()), None);
        }
        if let Some(typed) = step.get("type").and_then(Json::as_array) {
            let target = typed[0].as_str().unwrap();
            let Some((input, form)) = drawn.inputs.get(target).cloned() else {
                diffs.push(format!("nothing rendered for {target}"));
                break;
            };
            let text = Value::from(typed[1].as_str().unwrap_or_default());
            match input.props.get("value") {
                Some(Value::Assign(assign)) => runtime.write_binding(assign, text),
                _ => {
                    let name = input.props.get("name").map(Value::js_string).unwrap_or_default();
                    runtime.set_field(form.as_deref(), Some("input"), &name, text);
                }
            }
        } else {
            let target = step["click"].as_str().unwrap();
            let Some((button, form)) = drawn.buttons.get(target).cloned() else {
                diffs.push(format!("nothing rendered for {target}"));
                break;
            };
            let label = button.props.get("label").map(Value::js_string).unwrap_or_default();
            runtime.press(&label, button.props.get("action"), form.as_deref());
        }
        settle(&mut runtime, &tools, &mut calls);
    }
    let want = expected["events"].as_array().cloned().unwrap_or_default();
    let got: Vec<Json> = runtime.take_events().iter().map(|e| e.to_json()).collect();
    let events_ok = want.len() == got.len()
        && want.iter().zip(&got).all(|(w, g)| {
            w.as_object().unwrap().iter().all(|(k, v)| same(v, g.get(k).unwrap_or(&Json::Null)))
        });
    if !events_ok {
        diffs.push(format!("events: expected {}, got {}", Json::Array(want), Json::Array(got)));
    }
    if let Some(state) = expected["state"].as_object() {
        for (key, value) in state {
            let stored = runtime.state().get(key).map_or(Json::Null, Value::to_json);
            if !same(&stored, value) {
                diffs.push(format!("state {key}: expected {value}, got {stored}"));
            }
        }
    }
    if let Some(wanted) = expected.get("toolCalls") {
        let mut unique: Vec<Json> = Vec::new();
        for call in calls {
            if unique.last() != Some(&call) {
                unique.push(call);
            }
        }
        if !same(wanted, &Json::Array(unique.clone())) {
            diffs.push(format!("toolCalls: expected {wanted}, got {}", Json::Array(unique)));
        }
    }
    diffs
}

#[test]
fn spec_conformance_interaction_cases() {
    let library = spec_library();
    let results: BTreeMap<String, Vec<String>> = cases(&fixtures().join("spec-1.0"))
        .into_iter()
        .filter_map(|(id, files)| {
            let interactions = files.get("interactions.json")?;
            let spec: Json = serde_json::from_str(interactions).unwrap();
            Some((format!("{id}#interactions"), run_interactions(&library, &files["input.oui"], &spec)))
        })
        .collect();
    assert_eq!(results.len(), 12);
    report("spec-1.0 interactions", &results);
}
