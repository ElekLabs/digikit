use super::MountFailure;

/// The wire shape of a refused mount, shared with the page's parse test.
#[test]
fn a_mount_failure_serializes_as_kind_and_message() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../ui/tests/fixtures/mount-failures.json"
    ))
    .unwrap();
    assert_eq!(
        serde_json::to_value(MountFailure::firmware_missing()).unwrap(),
        fixture["firmware-missing"]
    );
    assert_eq!(
        serde_json::to_value(MountFailure::other("not this firmware")).unwrap(),
        fixture["other"]
    );
}
