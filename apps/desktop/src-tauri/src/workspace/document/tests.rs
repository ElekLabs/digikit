use super::*;
use serde_json::{Value, json};

// The same fixture is read by apps/desktop/ui/tests/workspace-document.test.ts: the two sides must agree on the fields.
const FIXTURE: &str = include_str!("../../../../ui/tests/fixtures/workspace-documents.json");

#[test]
fn the_shared_fixture_reads_as_the_expected_fields() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    for name in ["v1", "legacy2", "current"] {
        let doc = Document::parse(fixture["documents"][name].to_string().as_bytes()).unwrap();
        let got = serde_json::to_value(&doc).unwrap();
        let want = &fixture["expect"][name];
        for key in ["schema", "name", "target", "origin", "checkpoint"] {
            assert_eq!(got[key], want[key], "{name}.{key}");
        }
    }
}

#[test]
fn a_target_of_another_kind_is_refused() {
    let mut doc: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut v2 = doc["documents"]["v2"].take();
    v2["target"] = json!({"kind": "cloud"});
    assert!(Document::parse(v2.to_string().as_bytes()).is_err());
}

#[test]
fn a_legacy_manifest_opens_and_the_next_save_moves_it_to_the_new_name() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join(LEGACY_MANIFEST),
        fixture["documents"]["v1"].to_string(),
    )
    .unwrap();
    let root = dir.path().canonicalize().unwrap();
    let doc = Document::open(&root).unwrap();
    doc.publish(&root).unwrap();
    assert!(!root.join(LEGACY_MANIFEST).exists());
    let saved: Value = serde_json::from_slice(&fs::read(root.join(MANIFEST)).unwrap()).unwrap();
    assert_eq!(saved["schema"], "dk.workspace/2");
    assert_eq!(Document::open(&root).unwrap().name, "Old");
}
