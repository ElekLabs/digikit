use super::*;

#[test]
fn a_hundred_busy_passes_note_the_start_and_the_end_only() {
    let mut w = PendingWatch::new();
    let p = PackageId(9);
    let mut notes = 0;
    assert_eq!(w.waiting_for(), None);
    for _ in 0..100 {
        notes += w.observe(p, E_BUSY, Some(1)).is_some() as u32;
        assert_eq!(w.waiting_for(), Some(p), "visible while it waits");
    }
    let done = w.observe(p, OK, None).unwrap();
    notes += 1;
    assert!(!done.waiting());
    assert_eq!(notes, 2);
    assert_eq!(w.waiting_for(), None);
}

#[test]
fn a_change_of_task_or_result_is_noted_again() {
    let mut w = PendingWatch::new();
    let p = PackageId(9);
    assert!(w.observe(p, E_BUSY, Some(0)).is_some());
    assert!(w.observe(p, E_BUSY, Some(0)).is_none());
    assert_eq!(w.observe(p, E_BUSY, Some(1)).map(|n| n.task), Some(1));
    assert!(w
        .observe(p, -5, None)
        .is_some_and(|n| !n.waiting() && n.status == -5));
    assert_eq!(w.waiting_for(), None);
}

#[test]
fn a_wait_ended_by_another_path_is_forgotten() {
    let mut w = PendingWatch::new();
    let p = PackageId(9);
    assert!(w.observe(p, E_BUSY, Some(1)).is_some());
    w.follow(Some(p));
    assert_eq!(w.waiting_for(), Some(p), "still pending: kept");
    assert!(w.observe(p, E_BUSY, Some(1)).is_none());
    // another path finished the take-down
    w.follow(None);
    assert_eq!(w.waiting_for(), None);
    assert!(
        w.observe(p, E_BUSY, Some(1)).is_some(),
        "a new wait is noted again"
    );
    w.follow(Some(PackageId(3)));
    assert_eq!(
        w.waiting_for(),
        None,
        "another package pends: the old wait is gone"
    );
}
