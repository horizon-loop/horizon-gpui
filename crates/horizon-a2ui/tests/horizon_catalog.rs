//! The HorizonUI catalog: it loads, it matches the web repo's generated `a2ui/catalog.json` when that checkout sits
//! beside this one, and the shared fixtures (`fixtures/`, copied from `horizon-ui/a2ui/fixtures`) validate strictly
//! and resolve without errors.

use std::path::Path;

use horizon_a2ui::catalog::{Catalog, HORIZON_CATALOG_ID};
use horizon_a2ui::processor::{MessageProcessor, ValidationConfig};
use serde_json::Value;

fn manifest() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn catalog_loads_with_basic_and_horizon_components() {
    let catalog = Catalog::horizon();
    assert_eq!(catalog.id, HORIZON_CATALOG_ID);
    assert_eq!(catalog.protocol_version, "1.0");
    for name in [
        "Text", "Row", "Column", "ChoicePicker", "Modal", "CheckBox", "PermissionPrompt", "DiffReview", "ToolRun",
        "Blueprint", "Question", "ReviewFinding",
    ] {
        assert!(catalog.component(name).is_some(), "{name} missing");
    }
    let column = catalog.component("Column").unwrap();
    assert!(column.properties.contains_key("gap"), "Column carries HorizonUI's gap");
    assert!(column.refs.iter().any(|path| path.steps.len() == 1), "Column.children is a ChildList");
    assert!(catalog.component("PermissionPrompt").unwrap().actions.contains(&"onDecision".to_owned()));
    assert!(catalog.component("ReviewFinding").unwrap().actions.contains(&"onApplyFix".to_owned()));
}

/// Fails when the vendored copy drifts from the web repo's generated catalog (skipped without that checkout).
#[test]
fn vendored_catalog_matches_web_repo() {
    let web = manifest().join("../../../horizon-ui/a2ui");
    if !web.exists() {
        eprintln!("horizon-ui checkout not found beside horizon-gpui; drift check skipped");
        return;
    }
    let read = |path: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(read(&web.join("catalog.json")), read(&manifest().join("../horizon-a2ui-core/catalogs/horizon_catalog.json")), "catalog");
    for entry in std::fs::read_dir(manifest().join("fixtures")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap();
        assert_eq!(read(&web.join("fixtures").join(name)), read(&path), "fixture {name:?}");
    }
}

#[test]
fn fixtures_validate_and_resolve() {
    let mut count = 0;
    for entry in std::fs::read_dir(manifest().join("fixtures")).unwrap() {
        let path = entry.unwrap().path();
        let messages: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut processor = MessageProcessor::new([Catalog::horizon()]).with_validation(ValidationConfig::STRICT);
        processor.process(&messages).unwrap_or_else(|error| panic!("{path:?}: {error} at {:?}", error.path));
        for surface in processor.surfaces() {
            let instances = processor.instances(surface);
            assert!(instances.len() > 1, "{path:?} renders nothing");
            for (key, id, scope) in instances {
                let resolved = processor.resolve(surface, &id, &scope).unwrap();
                assert!(resolved.errors.is_empty(), "{path:?} {key}: {:?}", resolved.errors);
            }
        }
        count += 1;
    }
    assert_eq!(count, 7);
}
