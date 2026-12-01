use super::*;
use serde_json::{Value, json};

// The same fixture is read by apps/desktop/ui/tests/session-document.test.ts: the two sides must agree on the fields.
const FIXTURE: &str = include_str!("../../../../ui/tests/fixtures/session-documents.json");

#[test]
fn the_shared_fixture_reads_as_the_expected_fields() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    for name in ["v1", "v2"] {
        let doc = Document::parse(fixture["documents"][name].to_string().as_bytes()).unwrap();
        let got = serde_json::to_value(&doc).unwrap();
        let want = &fixture["expect"][name];
        for key in ["schema", "name", "target", "checkpoint"] {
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
