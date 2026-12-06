//! Replays the A2UI project's shared conformance suites (vendored in `tests/a2ui-spec`, see its ATTRIBUTION) against
//! this renderer's core. Each suite runs every case of protocol version 1.0 (and the version-agnostic ones); a case
//! this renderer does not support is listed in `SKIP` with the reason, and a `SKIP` entry that matches no case fails
//! the run, so the list cannot go stale.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use horizon_a2ui_core::catalog::{BASIC_CATALOG_ID, Catalog};
use horizon_a2ui_core::data_model::{DataModel, resolve as resolve_path};
use horizon_a2ui_core::error::{A2uiError, ErrorKind};
use horizon_a2ui_core::eval::{Env, Mode, Scope};
use horizon_a2ui_core::expression::{Expr, parse_template};
use horizon_a2ui_core::functions::{Functions, to_number};
use horizon_a2ui_core::message::RendererMessage;
use horizon_a2ui_core::processor::{MessageProcessor, ValidationConfig};
use horizon_a2ui_core::regex_subset::Regex;
use horizon_a2ui_core::resolve::unescape;
use serde_json::{Map, Value, json};

fn spec_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/a2ui-spec")
}

fn load_suite(name: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(spec_root().join("conformance/core").join(name)).expect("suite file");
    let cases: Value = serde_yaml_ng::from_str(&text).expect("suite is YAML");
    let cases = cases.as_array().expect("suite is a list").clone();
    assert!(!cases.is_empty(), "{name} has no cases");
    cases
}

fn load_json(relative: &str) -> Value {
    let text =
        std::fs::read_to_string(spec_root().join(relative)).unwrap_or_else(|_| panic!("missing fixture {relative}"));
    serde_json::from_str(&text).expect("fixture is JSON")
}

/// Cases this renderer does not run, with the reason.
const SKIP: &[(&str, &str)] = &[
    // functions.yaml
    ("test_function_invalid_argument_schema_error", "argument values are not validated against full JSON Schema"),
    ("test_evaluate_function_v10_catalog_of_other_protocol_version_errors", "needs a v0.9 catalog build path"),
    // message_processor_v1_0.yaml
    ("test_v091_version_string_compatibility", "this renderer speaks protocol 1.0 only"),
    ("test_v10_get_renderer_data_model_excludes_surface_without_default_from_v09", "this renderer speaks 1.0 only"),
    ("test_v10_get_renderer_data_model_filters_by_surface_protocol_version", "this renderer speaks 1.0 only"),
    ("test_v10_update_components_mismatched_catalog_protocol_version_error", "v0.9 catalogs are not loaded"),
    ("test_v10_inline_catalog_id_and_metadata_standard_only_beside_inline_id", "inline catalogs declaring `id`"),
    ("test_v10_component_catalog_override", "stub catalogs that declare no components"),
    ("test_v10_at_prefixed_envelope_coexists_with_custom_component_properties", "legacy envelope routing"),
    ("test_v10_legacy_catalog_id_routes_by_default_catalog_schema", "legacy unprefixed catalogId routing"),
    ("test_v10_legacy_catalog_id_routes_when_target_declares_non_string_catalog_id", "legacy catalogId routing"),
    ("test_v10_custom_envelope_properties_declared_in_combiner_branches", "catalog combiner branches are not merged"),
];

#[derive(Default)]
struct Report {
    passed: usize,
    skipped: Vec<String>,
    failed: Vec<String>,
}

impl Report {
    fn run(&mut self, case: &Value, run: impl FnOnce(&Value) -> Result<(), String>) {
        let name = case["name"].as_str().unwrap_or("?").to_owned();
        if let Some((_, reason)) = SKIP.iter().find(|(skip, _)| *skip == name) {
            self.skipped.push(format!("{name}: {reason}"));
            return;
        }
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(case))) {
            Ok(Ok(())) => self.passed += 1,
            Ok(Err(message)) => self.failed.push(format!("{name}: {message}")),
            Err(_) => self.failed.push(format!("{name}: panicked")),
        }
    }

    fn skip(&mut self, case: &Value, reason: &str) {
        self.skipped.push(format!("{}: {reason}", case["name"].as_str().unwrap_or("?")));
    }

    fn finish(self, suite: &str) {
        eprintln!("{suite}: {} passed, {} skipped, {} failed", self.passed, self.skipped.len(), self.failed.len());
        for skipped in &self.skipped {
            eprintln!("  skipped {skipped}");
        }
        assert!(self.failed.is_empty(), "{suite} failures:\n{}", self.failed.join("\n"));
    }
}

fn version(case: &Value) -> Option<&str> {
    case.get("protocolVersion").or_else(|| case.pointer("/catalog/protocolVersion")).and_then(Value::as_str)
}

/// JSON equality where numbers compare by value (`1` == `1.0`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// `expected` holds a subset of `actual`'s keys (recursively for objects); `null` matches an absent key.
fn subset(expected: &Value, actual: &Value) -> bool {
    match (expected, actual) {
        (Value::Object(e), Value::Object(a)) => e.iter().all(|(k, v)| match a.get(k) {
            Some(actual) => subset(v, actual),
            None => v.is_null(),
        }),
        _ => same(expected, actual),
    }
}

fn message_matches(pattern: &str, message: &str) -> bool {
    message.contains(pattern) || Regex::new(pattern).is_ok_and(|regex| regex.is_match(message))
}

fn category_matches(category: &str, kind: ErrorKind) -> bool {
    match category {
        "ValidationError" => matches!(kind, ErrorKind::Validation | ErrorKind::Integrity | ErrorKind::Recursion),
        "IntegrityError" => matches!(kind, ErrorKind::Integrity | ErrorKind::Recursion),
        "RecursionError" => kind == ErrorKind::Recursion,
        "CatalogError" => kind == ErrorKind::Catalog,
        "DataError" => kind == ErrorKind::Data,
        "ExpressionError" => kind == ErrorKind::Expression,
        "ParseError" => kind == ErrorKind::Parse,
        _ => false,
    }
}

/// Checks an `expectError` block against an error and the error messages the processor queued.
fn check_error(expected: &Value, error: &A2uiError, outbound: &[RendererMessage]) -> Result<(), String> {
    let fail = |what: &str| Err(format!("{what}: expected {expected}, got {error:?}"));
    if let Some(category) = expected.get("category").and_then(Value::as_str)
        && !category_matches(category, error.kind)
    {
        return fail("category");
    }
    if let Some(message) = expected.get("message").and_then(Value::as_str)
        && !message_matches(message, &error.message)
    {
        return fail("message");
    }
    if let Some(code) = expected.get("code").and_then(Value::as_str)
        && code != error.code
    {
        return fail("code");
    }
    for key in ["surfaceId", "path", "functionCallId"] {
        let actual = match key {
            "surfaceId" => &error.surface_id,
            "path" => &error.path,
            _ => &error.function_call_id,
        };
        if let Some(value) = expected.get(key).and_then(Value::as_str)
            && actual.as_deref() != Some(value)
        {
            return fail(key);
        }
    }
    if let Some(renderer_error) = expected.get("rendererError") {
        let sent = outbound.iter().rev().find_map(|message| match message {
            RendererMessage::Error(_) => Some(message.to_json()),
            _ => None,
        });
        let Some(sent) = sent else { return fail("no renderer error sent") };
        let wanted = &renderer_error["error"];
        let got = &sent["error"];
        for key in ["code", "surfaceId", "functionCallId", "path"] {
            if let Some(value) = wanted.get(key)
                && got.get(key) != Some(value)
            {
                return Err(format!("rendererError.{key}: expected {renderer_error}, got {sent}"));
            }
        }
        if let Some(message) = wanted.get("message").and_then(Value::as_str)
            && !message_matches(message, got["message"].as_str().unwrap_or_default())
        {
            return Err(format!("rendererError.message: expected {renderer_error}, got {sent}"));
        }
    }
    Ok(())
}

fn expect_error_of(value: &Value) -> Option<&Value> {
    value.get("expectError").or_else(|| value.get("expect_error"))
}

// ---------------------------------------------------------------------------------------------------------------
// Catalogs and processors

/// A catalog from a case. Inline documents without a version take the case's (1.0); files keep the A2UI default.
fn load_catalog(document: &Value, inline: bool) -> Option<Arc<Catalog>> {
    let object = document.as_object()?;
    if object.get("catalogId").is_some() && object.len() == 2 && object.contains_key("protocolVersion") {
        let version = object["protocolVersion"].as_str().unwrap_or("1.0");
        return Some(Arc::new(Catalog::stub(object["catalogId"].as_str()?, version)));
    }
    let mut document = document.clone();
    if inline && document.get("protocolVersion").is_none() {
        document["protocolVersion"] = "1.0".into();
    }
    Catalog::from_json(&document).ok().map(Arc::new)
}

fn case_catalogs(case: &Value) -> Vec<Arc<Catalog>> {
    let mut catalogs = Vec::new();
    for path in case.get("catalogPaths").and_then(Value::as_array).into_iter().flatten().chain(case.get("catalogPath"))
    {
        let path = path.as_str().unwrap_or_default();
        if path == "catalogs/basic/v1/catalog.json" {
            catalogs.push(Catalog::basic());
        } else if let Some(catalog) = load_catalog(&load_json(path), false) {
            catalogs.push(catalog);
        }
    }
    for document in case.get("catalogs").and_then(Value::as_array).into_iter().flatten() {
        catalogs.extend(load_catalog(document, true));
    }
    if let Some(catalog) = case.get("catalog") {
        if let Some(schema) = catalog.get("catalogSchema") {
            catalogs.extend(load_catalog(schema, true));
        } else if catalog.get("catalogId").is_some() {
            catalogs.extend(load_catalog(catalog, true));
        }
    }
    catalogs
}

/// Every catalog id the messages of a case name.
fn named_catalog_ids(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                if matches!(key.as_str(), "catalogId" | "@catalogId")
                    && let Some(id) = value.as_str()
                {
                    out.push(id.to_owned());
                }
                named_catalog_ids(value, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| named_catalog_ids(item, out)),
        _ => {}
    }
}

fn expects_catalog_error(case: &Value) -> bool {
    let text = case.to_string();
    text.contains("CatalogError") || text.contains("CATALOG_NOT_FOUND")
}

/// The Basic Catalog plus the two local test functions `actions.yaml` calls.
fn basic_with_test_functions() -> Arc<Catalog> {
    let mut document = Catalog::basic().document.clone();
    for name in ["incrementCounter", "failingAction"] {
        document["functions"][name] =
            json!({ "type": "object", "returnType": "void", "properties": { "@call": { "const": name } } });
    }
    Arc::new(Catalog::from_json(&document).unwrap())
}

/// The case's catalogs; ids the messages name that no catalog defines become aliases of the Basic Catalog (the
/// reference harnesses do the same), unless the case is about a missing catalog.
fn processor_for(case: &Value, config: ValidationConfig) -> MessageProcessor {
    let catalogs = case_catalogs(case);
    let mut processor = MessageProcessor::new([]).with_validation(config);
    if catalogs.is_empty() {
        processor.add_catalog(basic_with_test_functions()).unwrap();
    }
    for catalog in catalogs {
        let _ = processor.add_catalog(catalog);
    }
    if !expects_catalog_error(case) {
        let mut ids = Vec::new();
        named_catalog_ids(case.get("steps").unwrap_or(&Value::Null), &mut ids);
        named_catalog_ids(case.get("messages").unwrap_or(&Value::Null), &mut ids);
        named_catalog_ids(case.get("payload").unwrap_or(&Value::Null), &mut ids);
        for id in ids {
            if !processor.catalogs().contains_key(&id) {
                processor.add_catalog(Arc::new(Catalog::basic().with_id(&id))).unwrap();
            }
        }
    }
    let functions = processor.functions_mut();
    functions.register("incrementCounter", |args, context| {
        let path = args["path"].as_str().unwrap_or("/count");
        let current = horizon_a2ui_core::data_model::lookup(context.data, &horizon_a2ui_core::data_model::segments(path)?)
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        context.write(path, json!(current + args["step"].as_f64().unwrap_or(1.0)))?;
        Ok(Value::Null)
    });
    functions.register("failingAction", |_, _| Err(A2uiError::execution("failingAction always fails")));
    processor
}

fn config_from(base: ValidationConfig, overrides: Option<&Value>) -> ValidationConfig {
    let Some(overrides) = overrides else { return base };
    let flag = |key: &str| overrides.get(key).and_then(Value::as_bool).unwrap_or(false);
    ValidationConfig {
        allow_orphan_components: flag("allowOrphanComponents"),
        allow_dangling_references: flag("allowDanglingReferences"),
        allow_missing_root: flag("allowMissingRoot"),
        allow_unknown_elements: flag("allowUnknownElements"),
        ..ValidationConfig::STRICT
    }
}

fn base_config(case: &Value) -> ValidationConfig {
    let base = if case.get("strictMode") == Some(&Value::Bool(false)) {
        ValidationConfig::RELAXED
    } else {
        ValidationConfig::STRICT
    };
    config_from(base, case.get("validationConfig"))
}

/// The surface expectations of `process_messages` and `validate` cases.
fn check_surfaces(processor: &MessageProcessor, expected: &Value) -> Result<(), String> {
    let Some(surfaces) = expected.get("surfaces").and_then(Value::as_object) else { return Ok(()) };
    for (id, wanted) in surfaces {
        let surface = processor.surface(id);
        if let Some(exists) = wanted.get("exists").and_then(Value::as_bool)
            && exists != surface.is_some()
        {
            return Err(format!("surface {id}: exists should be {exists}"));
        }
        let Some(surface) = surface else {
            if wanted.get("exists") == Some(&Value::Bool(false)) {
                continue;
            }
            return Err(format!("surface {id} missing"));
        };
        if let Some(send) = wanted.get("sendDataModel")
            && send != &Value::Bool(surface.send_data_model)
        {
            return Err(format!("surface {id}: sendDataModel"));
        }
        if let Some(model) = wanted.get("dataModel")
            && !same(model, surface.data.root())
        {
            return Err(format!("surface {id}: dataModel {} != expected {model}", surface.data.root()));
        }
        if let Some(metadata) = wanted.get("metadata")
            && !same(metadata, surface.metadata.as_ref().unwrap_or(&Value::Null))
        {
            return Err(format!("surface {id}: metadata"));
        }
        let instances: BTreeMap<String, (String, Scope)> =
            processor.instances(surface).into_iter().map(|(key, id, scope)| (key, (id, scope))).collect();
        let resolved = |key: &str| {
            let (component_id, scope) = instances.get(key)?;
            let mut props = processor.resolve(surface, component_id, scope)?;
            let component = surface.component(component_id)?;
            props.props.insert("component".into(), component["component"].clone());
            Some(props)
        };
        match wanted.get("components") {
            Some(Value::Array(list)) => {
                if list.len() != surface.components.len() {
                    return Err(format!(
                        "surface {id}: {} components, expected {}",
                        surface.components.len(),
                        list.len()
                    ));
                }
                for component in list {
                    let key = component["id"].as_str().unwrap_or_default();
                    let stored = surface.components.get(key).map(unescape);
                    if !stored.as_ref().is_some_and(|stored| subset(component, stored)) {
                        return Err(format!("surface {id}: component {key} is {stored:?}, expected {component}"));
                    }
                }
            }
            Some(Value::Object(map)) => {
                for (key, component) in map {
                    let actual = match resolved(key) {
                        Some(resolved) => Value::Object(resolved.props),
                        None => surface.components.get(key).map(unescape).unwrap_or(Value::Null),
                    };
                    if !subset(component, &actual) {
                        return Err(format!("surface {id}: instance {key} is {actual}, expected {component}"));
                    }
                }
            }
            _ => {}
        }
        for (field, map) in ["isValid", "validationErrors", "validationResults", "validationResult"]
            .iter()
            .filter_map(|field| Some((*field, wanted.get(*field)?.as_object()?)))
        {
            for (key, value) in map {
                let resolved = resolved(key).ok_or_else(|| format!("surface {id}: no instance {key}"))?;
                let actual = match field {
                    "isValid" => Value::Bool(resolved.is_valid()),
                    "validationErrors" => json!(resolved.messages()),
                    "validationResults" => Value::Array(
                        resolved
                            .checks
                            .iter()
                            .filter(|check| check.get("valid") != Some(&Value::Bool(true)))
                            .cloned()
                            .collect(),
                    ),
                    _ => resolved
                        .checks
                        .iter()
                        .find(|check| check.get("valid") != Some(&Value::Bool(true)))
                        .cloned()
                        .unwrap_or_else(|| json!({ "valid": true })),
                };
                let matches = if field == "validationResult" { subset(value, &actual) } else { same(value, &actual) };
                if !matches {
                    return Err(format!("surface {id}: {field}.{key} is {actual}, expected {value}"));
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// Suites

#[test]
fn data_model_suite() {
    let mut report = Report::default();
    for case in load_suite("data_model.yaml") {
        report.run(&case, |case| {
            let mut model = DataModel::new(case.get("initial").cloned().filter(|v| !v.is_null()).unwrap_or(json!({})));
            let watched: Vec<(u64, String)> = case
                .get("watch")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|path| {
                    let path = path.as_str().unwrap();
                    (model.watch(path).unwrap(), path.to_owned())
                })
                .collect();
            for step in case["steps"].as_array().unwrap() {
                let path = step.get("path").and_then(Value::as_str).unwrap_or("/");
                let outcome = match step["op"].as_str().unwrap() {
                    "get" => model.get(path).map(|value| {
                        if let Some(expected) = step.get("expect") {
                            assert!(
                                same(expected, value.unwrap_or(&Value::Null)),
                                "get {path}: {value:?} != {expected}"
                            );
                        }
                        if step.get("expect_absent") == Some(&Value::Bool(true)) {
                            assert!(value.is_none(), "get {path}: expected absent, got {value:?}");
                        }
                        match step.get("expect_type").and_then(Value::as_str) {
                            Some("list") => assert!(value.is_some_and(Value::is_array), "{path} should be a list"),
                            Some("object") => {
                                assert!(value.is_some_and(Value::is_object), "{path} should be an object")
                            }
                            _ => {}
                        }
                        Vec::new()
                    }),
                    "set" => model.set(path, step["value"].clone()),
                    "delete" => model.delete(path),
                    "dispose" => {
                        model.dispose();
                        Ok(Vec::new())
                    }
                    // Rust moves the written value into the model; there is no caller-side copy to mutate.
                    "mutate_input" => Ok(Vec::new()),
                    op => return Err(format!("unknown op {op}")),
                };
                match (outcome, expect_error_of(step)) {
                    (Err(error), Some(expected)) => check_error(expected, &error, &[])?,
                    (Err(error), None) => return Err(format!("{error}")),
                    (Ok(_), Some(expected)) => return Err(format!("expected error {expected}")),
                    (Ok(notified), None) => {
                        if let Some(expected) = step.get("expect_notified") {
                            let names: Vec<&str> = notified
                                .iter()
                                .filter_map(|id| {
                                    watched.iter().find(|(watch, _)| watch == id).map(|(_, path)| path.as_str())
                                })
                                .collect();
                            if json!(names) != *expected {
                                return Err(format!("notified {names:?}, expected {expected}"));
                            }
                        }
                        for (watched_path, value) in
                            step.get("expect_values").and_then(Value::as_object).into_iter().flatten()
                        {
                            let actual = model.get(watched_path).unwrap().cloned().unwrap_or(Value::Null);
                            if !same(value, &actual) {
                                return Err(format!("{watched_path} is {actual}, expected {value}"));
                            }
                        }
                    }
                }
            }
            Ok(())
        });
    }
    report.finish("data_model.yaml");
}

#[test]
fn data_context_suite() {
    let mut report = Report::default();
    for case in load_suite("data_context.yaml") {
        report.run(&case, |case| {
            let args = &case["args"];
            let context = args.get("contextPath").and_then(Value::as_str).unwrap_or("/");
            let actual = resolve_path(context, args["path"].as_str().unwrap());
            if json!(actual) != case["expect"] { Err(format!("{actual} != {}", case["expect"])) } else { Ok(()) }
        });
    }
    report.finish("data_context.yaml");
}

fn joined(parts: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for part in parts {
        match (out.last_mut(), part) {
            (Some(Value::String(last)), Value::String(text)) => last.push_str(text),
            (_, Value::String(text)) if text.is_empty() => {}
            _ => out.push(part.clone()),
        }
    }
    out
}

#[test]
fn expressions_suite() {
    let mut report = Report::default();
    for case in load_suite("expressions.yaml") {
        if case["action"] == "validate" {
            report.run(&case, run_validate);
            continue;
        }
        report.run(&case, |case| {
            let input = case["input"].as_str().unwrap();
            match (parse_template(input), expect_error_of(case)) {
                (Err(error), Some(expected)) => {
                    // The parser's ParseError is this crate's expression error.
                    let expected = json!({ "message": expected.get("message") });
                    check_error(&expected, &error, &[])
                }
                (Err(error), None) => Err(error.to_string()),
                (Ok(parts), Some(expected)) => Err(format!("parsed {parts:?}, expected error {expected}")),
                (Ok(parts), None) => {
                    let actual: Vec<Value> = parts.iter().map(Expr::to_json).collect();
                    let expected = joined(case["expect"].as_array().unwrap());
                    if same(&json!(joined(&actual)), &json!(expected)) {
                        Ok(())
                    } else {
                        Err(format!("{actual:?} != {expected:?}"))
                    }
                }
            }
        });
    }
    report.finish("expressions.yaml");
}

fn run_steps(case: &Value, processor: &mut MessageProcessor) -> Result<(), String> {
    let base = processor.validation();
    let mut steps: Vec<Value> = match case.get("steps").and_then(Value::as_array) {
        Some(steps) => steps.clone(),
        None => vec![json!({
            "messages": case.get("messages").or_else(|| case.get("payload")).cloned().unwrap_or(json!([])),
            "expect": case.get("expect").cloned().unwrap_or(Value::Null),
            "expectError": expect_error_of(case).cloned().unwrap_or(Value::Null),
        })],
    };
    // A case-level error expectation belongs to the last step.
    if case.get("steps").is_some()
        && let (Some(expected), Some(last)) = (expect_error_of(case), steps.last_mut())
        && expect_error_of(last).is_none_or(Value::is_null)
    {
        last["expectError"] = expected.clone();
    }
    for (index, step) in steps.iter().enumerate() {
        for path in step.get("addCatalogPaths").and_then(Value::as_array).into_iter().flatten() {
            let catalog = Catalog::from_json(&load_json(path.as_str().unwrap())).map_err(|e| e.to_string())?;
            processor.add_catalog(Arc::new(catalog)).map_err(|e| e.to_string())?;
        }
        processor.set_validation(config_from(base, step.get("validationConfig")));
        processor.drain_outbox();
        let messages = step.get("messages").or_else(|| step.get("payload")).cloned().unwrap_or(json!([]));
        let outcome = processor.process(&messages);
        let outbound = processor.drain_outbox();
        processor.set_validation(base);
        match (outcome, expect_error_of(step).filter(|e| !e.is_null())) {
            (Err(error), Some(expected)) => {
                check_error(expected, &error, &outbound).map_err(|e| format!("step {index}: {e}"))?
            }
            (Err(error), None) => return Err(format!("step {index}: unexpected {error}")),
            (Ok(()), Some(expected)) => return Err(format!("step {index}: expected error {expected}")),
            (Ok(()), None) => {}
        }
        if let Some(expected) = step.get("expect").filter(|e| !e.is_null()) {
            check_surfaces(processor, expected).map_err(|e| format!("step {index}: {e}"))?;
        }
    }
    if case.get("steps").is_some()
        && let Some(expected) = case.get("expect").filter(|e| !e.is_null())
    {
        check_surfaces(processor, expected)?;
    }
    Ok(())
}

fn run_validate(case: &Value) -> Result<(), String> {
    let mut processor = processor_for(case, base_config(case));
    run_steps(case, &mut processor)
}

fn run_processor_case(case: &Value) -> Result<(), String> {
    match case["action"].as_str().unwrap_or_default() {
        "process_messages" | "validate" => run_validate(case),
        "get_renderer_capabilities" => {
            let processor = processor_for(case, ValidationConfig::STRICT);
            let include = case.pointer("/args/includeInlineCatalogs").and_then(Value::as_bool).unwrap_or(false);
            let actual = processor.capabilities(include);
            if subset(&case["expect"], &actual) { Ok(()) } else { Err(format!("{actual} != {}", case["expect"])) }
        }
        "get_renderer_data_model" => {
            let mut processor = processor_for(case, ValidationConfig::RELAXED);
            run_steps(case, &mut processor)?;
            let actual = processor.data_model_metadata();
            if subset(&case["expect"], &actual) { Ok(()) } else { Err(format!("{actual} != {}", case["expect"])) }
        }
        action => Err(format!("unknown action {action}")),
    }
}

fn suite_of_processor_cases(name: &str) {
    let mut report = Report::default();
    for case in load_suite(name) {
        if !matches!(version(&case), None | Some("1.0")) {
            report.skip(&case, "protocol version before 1.0");
            continue;
        }
        report.run(&case, run_processor_case);
    }
    report.finish(name);
}

#[test]
fn message_processor_suite() {
    suite_of_processor_cases("message_processor_v1_0.yaml");
}

#[test]
fn data_pointer_and_deletion_suites() {
    suite_of_processor_cases("data_model_pointers.yaml");
    suite_of_processor_cases("data_deletion.yaml");
}

#[test]
fn index_function_suite() {
    suite_of_processor_cases("index_function.yaml");
}

#[test]
fn validation_result_suite() {
    suite_of_processor_cases("validation_result.yaml");
}

#[test]
fn reserved_keys_suite() {
    suite_of_processor_cases("reserved_keys.yaml");
}

#[test]
fn composition_constraints_suite() {
    suite_of_processor_cases("composition_constraints.yaml");
}

#[test]
fn error_responses_suite() {
    suite_of_processor_cases("error_responses.yaml");
}

#[test]
fn functions_suite() {
    let mut report = Report::default();
    for case in load_suite("functions.yaml") {
        if case["action"] == "validate" {
            report.run(&case, run_validate);
            continue;
        }
        if version(&case) == Some("v0.9") && case.get("surface").is_some() {
            report.skip(&case, "v0.9 catalog resolution");
            continue;
        }
        report.run(&case, |case| {
            let functions = Functions::default();
            let data = case.get("dataModel").cloned().unwrap_or(json!({}));
            let mut call = Map::new();
            call.insert("@call".into(), case["function"].clone());
            call.insert("args".into(), case.get("args").cloned().unwrap_or(json!({})));
            let outcome = if let Some(surface) = case.get("surface") {
                let catalogs: BTreeMap<String, Arc<Catalog>> =
                    case_catalogs(case).into_iter().map(|catalog| (catalog.id.clone(), catalog)).collect();
                if let Some(id) = case.get("catalogId").and_then(Value::as_str) {
                    call.insert("catalogId".into(), id.into());
                }
                let default = surface.get("catalogId").and_then(Value::as_str);
                let env = Env::detached(&data, &catalogs, &functions, default);
                env.call(&call, &Scope::root(), Mode::Binding, None)
            } else {
                let catalogs: BTreeMap<String, Arc<Catalog>> = [(BASIC_CATALOG_ID.to_owned(), Catalog::basic())].into();
                let env = Env::detached(&data, &catalogs, &functions, Some(BASIC_CATALOG_ID));
                env.call(&call, &Scope::root(), Mode::Action, None)
            };
            match (outcome, expect_error_of(case)) {
                (Err(error), Some(expected)) => check_error(expected, &error, &[]),
                (Err(error), None) => Err(error.to_string()),
                (Ok(value), Some(expected)) => Err(format!("got {value}, expected error {expected}")),
                (Ok(value), None) => {
                    let expected = case.get("expect").unwrap_or(&Value::Null);
                    // Cases without a version state v0.9 results, where validators return a plain boolean.
                    let value = match (expected, &value) {
                        (Value::Bool(_), Value::Object(result)) if version(case) != Some("1.0") => {
                            result["valid"].clone()
                        }
                        _ => value,
                    };
                    if same(expected, &value) { Ok(()) } else { Err(format!("got {value}, expected {expected}")) }
                }
            }
        });
    }
    report.finish("functions.yaml");
}

#[test]
fn actions_suite() {
    let mut report = Report::default();
    for case in load_suite("actions.yaml") {
        if version(&case) != Some("1.0") {
            report.skip(&case, "v0.9 action shape (`path` bindings)");
            continue;
        }
        report.run(&case, |case| {
            let surface_id = case.get("surfaceId").and_then(Value::as_str).unwrap_or("main");
            let mut processor = processor_for(case, ValidationConfig::RELAXED);
            let create = json!({ "version": "1.0", "createSurface": {
                "surfaceId": surface_id, "catalogId": BASIC_CATALOG_ID,
                "dataModel": case.get("dataModel").cloned().unwrap_or(json!({})),
            } });
            processor.process(&create).map_err(|e| e.to_string())?;
            let path = case.get("scope").and_then(Value::as_str).unwrap_or("/");
            let scope = match path.rsplit_once('/') {
                Some((list, index)) if index.parse::<usize>().is_ok() && path != "/" => {
                    Scope::root().item(list, index.parse().unwrap())
                }
                _ => Scope { path: path.to_owned(), indices: Vec::new() },
            };
            let source = case.get("sourceComponentId").and_then(Value::as_str).unwrap_or("source");
            let action = &case["actionPayload"];
            let outcome = if case.get("userActivation") == Some(&Value::Bool(false))
                && let Some(call) = action.get("functionCall").and_then(Value::as_object)
            {
                // A function call outside a user gesture evaluates like a binding.
                let surface = processor.surface(surface_id).unwrap();
                processor
                    .env(surface)
                    .call(call, &scope, Mode::Binding, None)
                    .map(|_| None)
                    .map_err(|e| e.with_surface(surface_id))
            } else {
                processor.run_action(surface_id, source, action, &scope, case.get("metadata").cloned())
            };
            let outbound = processor.drain_outbox();
            match (outcome, expect_error_of(case)) {
                (Err(error), Some(expected)) => check_error(expected, &error, &outbound)?,
                (Err(error), None) => return Err(error.to_string()),
                (Ok(event), Some(expected)) => return Err(format!("dispatched {event:?}, expected error {expected}")),
                (Ok(event), None) => {
                    let expected = case.get("expectDispatched").unwrap_or(&Value::Null);
                    match (event, expected) {
                        (None, Value::Null) => {}
                        (Some(event), Value::Object(expected)) => {
                            let sent = RendererMessage::Action(event).to_json()["action"].clone();
                            for (key, value) in expected {
                                let actual = match key.as_str() {
                                    "timestampIso8601" => {
                                        Value::Bool(sent["timestamp"].as_str().is_some_and(|t| t.ends_with('Z')))
                                    }
                                    key => sent.get(key).cloned().unwrap_or(Value::Null),
                                };
                                if !same(value, &actual) {
                                    return Err(format!("{key} is {actual}, expected {value}"));
                                }
                            }
                        }
                        (event, expected) => return Err(format!("dispatched {event:?}, expected {expected}")),
                    }
                }
            }
            if let Some(model) = case.get("expectDataModel") {
                let actual = processor.surface(surface_id).unwrap().data.root();
                if !same(model, actual) {
                    return Err(format!("data model {actual}, expected {model}"));
                }
            }
            Ok(())
        });
    }
    report.finish("actions.yaml");
}

#[test]
fn skip_list_names_real_cases() {
    let mut names = Vec::new();
    for suite in ["functions.yaml", "message_processor_v1_0.yaml", "error_responses.yaml", "actions.yaml"] {
        names.extend(load_suite(suite).iter().filter_map(|case| case["name"].as_str().map(str::to_owned)));
    }
    for (name, _) in SKIP {
        assert!(names.iter().any(|case| case == name), "SKIP entry {name} matches no case");
    }
    let _ = to_number(&Value::Null);
}
