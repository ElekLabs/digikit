use super::*;

#[test]
fn a_call_with_a_limit_ends_in_a_timeout_when_the_controller_never_answers() {
    // The receiver is held and never read: the only way out of the call is its limit.
    let (sender, _unanswered) = mpsc::channel();
    let handle = Handle {
        sender,
        events: Events::default(),
        working: Arc::new(AtomicBool::new(false)),
    };
    let error = handle
        .call_within("checkpoint", json!({}), Some(Duration::from_millis(5)))
        .unwrap_err();
    assert_eq!(error.code, code::TIMEOUT);
}
