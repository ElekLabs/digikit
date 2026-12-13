use super::Tracked;
use crate::workspace::bundle::tests::document;

#[test]
fn discarding_a_workspace_drops_its_tracked_document_and_only_its_own() {
    let tracked = Tracked::default();
    tracked.hold(Some((document(), "/folder".into()))).unwrap();
    tracked.forget("another").unwrap();
    assert!(tracked.0.lock().unwrap().is_some());
    tracked.forget("fixture").unwrap();
    assert!(tracked.0.lock().unwrap().is_none());
}
