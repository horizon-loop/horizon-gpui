//! Replays the A2UI Basic Catalog's example message streams and the specification's contact form stream (vendored in
//! `tests/a2ui-spec`, see its ATTRIBUTION): every message validates strictly, and every instance of every surface
//! resolves without evaluation errors.

use std::path::Path;

use horizon_a2ui_core::message::RendererMessage;
use horizon_a2ui_core::processor::{MessageProcessor, ValidationConfig};
use serde_json::Value;

fn replay(name: &str, messages: &Value) -> Result<usize, String> {
    // The incremental examples stream components before their parents arrive: completeness is checked at the end.
    let progressive = ValidationConfig {
        allow_orphan_components: true,
        allow_dangling_references: true,
        allow_missing_root: true,
        ..ValidationConfig::STRICT
    };
    let config = if name.contains("incremental") { progressive } else { ValidationConfig::STRICT };
    let mut processor = MessageProcessor::default().with_validation(config);
    processor.process(messages).map_err(|error| format!("{name}: {error} at {:?}", error.path))?;
    let mut instances = 0;
    for surface in processor.surfaces() {
        for (key, id, scope) in processor.instances(surface) {
            let resolved = processor.resolve(surface, &id, &scope).ok_or_else(|| format!("{name}: {key} missing"))?;
            if let Some(error) = resolved.errors.first() {
                return Err(format!("{name}: {key}: {error}"));
            }
            instances += 1;
        }
    }
    if let Some(error) = processor.drain_outbox().iter().find(|message| matches!(message, RendererMessage::Error(_))) {
        return Err(format!("{name}: reported {error:?}"));
    }
    Ok(instances)
}

#[test]
fn basic_catalog_examples_replay() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/a2ui-spec/catalogs/basic/v1/examples");
    let mut entries: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|entry| entry.unwrap().path()).collect();
    entries.sort();
    assert!(entries.len() >= 40, "examples missing");
    let mut failures = Vec::new();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let example: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        match replay(&name, &example["messages"]) {
            Ok(instances) => assert!(instances > 0, "{name} rendered nothing"),
            Err(error) => failures.push(error),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn specification_contact_form_stream_replays() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/a2ui-spec/specification/v1_0/test/cases/contact_form_example.jsonl");
    let text = std::fs::read_to_string(path).unwrap();
    let mut processor = MessageProcessor::default().with_validation(ValidationConfig::STRICT);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    // All but the last line build the form; the last deletes it.
    let (build, delete) = lines.split_at(lines.len() - 1);
    for line in build {
        assert!(processor.process_str(line).is_empty(), "{line}");
    }
    let surface = processor.surface("contact_form_1").expect("surface created");
    assert_eq!(surface.data.get("/contact/firstName").unwrap(), Some(&Value::from("John")));
    let instances = processor.instances(surface);
    assert!(instances.iter().any(|(key, ..)| key == "submit_button"));
    for (_, id, scope) in &instances {
        assert!(processor.resolve(surface, id, scope).unwrap().errors.is_empty(), "{id}");
    }
    assert!(processor.process_str(delete[0]).is_empty());
    assert!(processor.surface("contact_form_1").is_none());
}
