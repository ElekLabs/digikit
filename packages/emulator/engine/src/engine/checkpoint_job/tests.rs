use super::*;
#[test]
fn the_link_is_quiet_after_a_run_of_unchanged_frames() {
    let mut quiet = Quiet::default();
    assert!(
        !quiet.observe(5, 0, 1000),
        "the first look starts the count"
    );
    assert!(!quiet.observe(5, 0, 1000 + QUIET_FRAMES - 1));
    assert!(quiet.observe(5, 0, 1000 + QUIET_FRAMES));
}

#[test]
fn a_change_or_a_pending_byte_restarts_the_count() {
    let mut quiet = Quiet::default();
    quiet.observe(5, 0, 0);
    assert!(quiet.observe(5, 0, QUIET_FRAMES));
    assert!(!quiet.observe(6, 0, QUIET_FRAMES + 1), "a unit moved");
    assert!(!quiet.observe(6, 0, 2 * QUIET_FRAMES));
    assert!(quiet.observe(6, 0, 2 * QUIET_FRAMES + 1));
    assert!(
        !quiet.observe(6, 3, 10 * QUIET_FRAMES),
        "bytes pending: never quiet"
    );
    assert!(!quiet.observe(6, 0, 10 * QUIET_FRAMES + 1), "just drained");
    assert!(quiet.observe(6, 0, 11 * QUIET_FRAMES + 1));
}
