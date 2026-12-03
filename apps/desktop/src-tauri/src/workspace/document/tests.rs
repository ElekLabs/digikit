use super::*;
use serde_json::{Value, json};

// The same fixture is read by apps/desktop/ui/tests/workspace-document.test.ts: the two sides must agree on every field.
const FIXTURE: &str = include_str!("../../../../ui/tests/fixtures/workspace-documents.json");

#[test]
fn the_shared_fixture_reads_as_the_expected_document_in_every_field() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    for (name, raw) in fixture["documents"].as_object().unwrap() {
        let doc = Document::parse(raw.to_string().as_bytes()).unwrap();
        assert_eq!(
            serde_json::to_value(&doc).unwrap(),
            fixture["expect"][name],
            "{name}"
        );
    }
}

#[test]
fn the_shared_fixture_refuses_what_it_lists_as_refused() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    for (name, raw) in fixture["refused"].as_object().unwrap() {
        assert!(
            Document::parse(raw.to_string().as_bytes()).is_err(),
            "{name}"
        );
    }
}

#[test]
fn a_document_that_names_a_target_it_has_no_section_for_is_refused() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut hardware = fixture["documents"]["hardwareOnly"].clone();
    hardware["target"] = json!("emulator");
    assert!(Document::parse(hardware.to_string().as_bytes()).is_err());
    let mut full = fixture["documents"]["full"].clone();
    full.as_object_mut().unwrap().remove("hardware");
    full["target"] = json!("hardware");
    assert!(Document::parse(full.to_string().as_bytes()).is_err());
}

#[test]
fn unknown_fields_are_not_carried_through_a_parse_and_publish() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut full = fixture["documents"]["full"].clone();
    full["future"] = json!(1);
    full["emulator"]["future"] = json!(2);
    let doc = Document::parse(full.to_string().as_bytes()).unwrap();
    assert_eq!(
        serde_json::to_value(&doc).unwrap(),
        fixture["expect"]["full"]
    );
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
    assert_eq!(saved["schema"], "dk.workspace/3");
    assert_eq!(Document::open(&root).unwrap().name(), "Old");
}
