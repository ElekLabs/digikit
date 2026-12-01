use super::*;
use dkrt_tables::{PlatformTables, Quiet, TableError, STUCK_POLLS};

#[test]
fn t3_after_vacate_no_column_points_into_the_consumers_range_and_after_stop_none_into_the_owners() {
    let (mut t, mut w, _) = setup(Readers::UI);
    let consumer = 0x0010_0000..0x0011_0000;
    let owner = 0x0020_0000..0x0021_0000;
    t.add(&mut w, A, 1, &row(0x0010_0040, 1)).unwrap();
    t.add(&mut w, A, 2, &row(0x0010_0080, 2)).unwrap();
    t.hold(&mut w, at(2), 3, &row(0x0020_0010, 3)).unwrap();
    assert_eq!(w.words_in(t.desc(), consumer.clone()), 2);
    t.vacate_consumer(&mut w, A);
    assert_eq!(w.words_in(t.desc(), consumer), 0);
    assert_eq!(w.words_in(t.desc(), owner.clone()), 1);
    assert_eq!(t.vacate_holder(&mut w), 1);
    assert_eq!(w.words_in(t.desc(), owner), 0);
    assert!(w.is_vacant(t.desc(), 2));
    assert_eq!(t.holder(), None);
}

#[test]
fn vacating_twice_vacates_a_row_once() {
    let (mut t, mut w, _) = setup(Readers::UI);
    t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    assert_eq!(t.vacate_consumer(&mut w, A), 1);
    assert_eq!(t.vacate_consumer(&mut w, A), 0);
    // the row is retiring now: neither vacate writes it again
    assert_eq!(t.vacate_holder(&mut w), 0);
    assert_eq!(
        w.log()
            .iter()
            .filter(|x| matches!(x, crate::Write::Vacate { .. }))
            .count(),
        1
    );
}

#[test]
fn t4_a_task_read_row_is_not_reused_before_the_tasks_are_parked() {
    let (mut t, mut w, c) = setup(Readers::TASK | Readers::UI);
    for k in 0..ROWS {
        t.add(&mut w, A, k as u32, &row(0x1000, 1)).unwrap();
    }
    t.vacate_consumer(&mut w, A);
    assert_eq!(t.sweep(&mut w, &c), 0);
    assert_eq!(t.add(&mut w, B, 50, &row(0x2000, 2)), Err(TableError::Full));
    assert_eq!(t.quiet(A), Quiet::Wait);
    c.park(true);
    assert_eq!(t.sweep(&mut w, &c), ROWS as u32);
    assert_eq!(t.quiet(A), Quiet::Yes);
    assert_eq!(t.add(&mut w, B, 50, &row(0x2000, 2)), Ok(at(0)));
}

#[test]
fn t4_a_parked_row_keeps_its_leaving_consumer_until_idle() {
    let (mut t, mut w, c) = setup(Readers::TASK);
    let n = t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    t.park(&mut w, n, &row(0xdead_0000, 0xaa)).unwrap();
    // a new reader sees the holder's bytes at once, but the old consumer's memory may still be read through a pointer from before
    assert_eq!(w.row(t.desc(), 0), row(0xdead_0000, 0xaa));
    assert_eq!(t.report().held, 1);
    assert_eq!(t.quiet(A), Quiet::Wait);
    t.sweep(&mut w, &c);
    assert_eq!(t.quiet(A), Quiet::Wait);
    c.park(true);
    t.sweep(&mut w, &c);
    assert_eq!(t.quiet(A), Quiet::Yes);
    // the row is still held, and the vacate of the consumer left it alone
    assert_eq!(t.report().held, 1);
    assert_eq!(t.vacate_consumer(&mut w, A), 0);
}

#[test]
fn add_at_refuses_a_parked_row_until_its_consumer_has_left() {
    let (mut t, mut w, c) = setup(Readers::TASK);
    let n = t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    t.park(&mut w, n, &row(0xdead_0000, 0xaa)).unwrap();
    assert_eq!(
        t.add_at(&mut w, n, B, 2, &row(0x2000, 2)),
        Err(TableError::Waiting)
    );
    // refused: the row and the leaving consumer are untouched
    assert_eq!(w.row(t.desc(), 0), row(0xdead_0000, 0xaa));
    assert_eq!(t.quiet(A), Quiet::Wait);
    c.park(true);
    t.sweep(&mut w, &c);
    assert_eq!(t.quiet(A), Quiet::Yes);
    assert_eq!(t.add_at(&mut w, n, B, 2, &row(0x2000, 2)), Ok(()));
    assert_eq!(t.consumer_of(n), B.0 + 1);
    // B leaves: vacate then quiet follow the normal path
    assert_eq!(t.vacate_consumer(&mut w, B), 1);
    assert_eq!(t.quiet(B), Quiet::Wait);
    t.sweep(&mut w, &c);
    assert_eq!(t.quiet(B), Quiet::Yes);
}

#[test]
fn a_ui_read_row_is_idle_at_once_once_the_writer_has_settled() {
    let (mut t, mut w, c) = setup(Readers::UI | Readers::IRQ);
    t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    w.settle_after(t.desc(), 0, 1);
    t.vacate_consumer(&mut w, A);
    assert_eq!(t.quiet(A), Quiet::Wait);
    assert_eq!(t.sweep(&mut w, &c), 0);
    assert_eq!(t.sweep(&mut w, &c), 1);
    assert_eq!(t.quiet(A), Quiet::Yes);
}

#[test]
fn a_row_that_never_becomes_idle_is_stuck_after_the_bound_and_never_reused() {
    let (mut t, mut w, c) = setup(Readers::TASK);
    t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    t.vacate_consumer(&mut w, A);
    for _ in 0..STUCK_POLLS - 1 {
        t.sweep(&mut w, &c);
        assert_eq!(t.quiet(A), Quiet::Wait);
    }
    t.sweep(&mut w, &c);
    assert_eq!(t.quiet(A), Quiet::Stuck);
    let r = t.report();
    assert_eq!((r.retiring, r.stuck), (0, 1));
    // a late park does not bring it back
    c.park(true);
    assert_eq!(t.sweep(&mut w, &c), 0);
    for k in 0..ROWS - 1 {
        t.add(&mut w, B, 10 + k as u32, &row(0, 0)).unwrap();
    }
    assert_eq!(t.add(&mut w, B, 99, &row(0, 0)), Err(TableError::Full));
    // the package is gone: its id is free to name another package
    assert_eq!(t.abandon(A), 1);
    assert_eq!(t.quiet(A), Quiet::Yes);
    assert_eq!(t.report().stuck, 1);
}

#[test]
fn a_parked_row_that_never_idles_reports_stuck_for_its_package_and_keeps_its_bytes() {
    let (mut t, mut w, c) = setup(Readers::TASK);
    let n = t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    t.park(&mut w, n, &row(0xdead_0000, 0xaa)).unwrap();
    for _ in 0..STUCK_POLLS {
        t.sweep(&mut w, &c);
    }
    assert_eq!(t.quiet(A), Quiet::Stuck);
    assert_eq!((t.report().held, t.report().stuck), (1, 0));
    assert_eq!(w.row(t.desc(), 0), row(0xdead_0000, 0xaa));
    assert_eq!(t.abandon(A), 1);
    assert_eq!(t.quiet(A), Quiet::Yes);
}

#[test]
fn a_waiting_row_with_one_still_waiting_is_wait_not_stuck() {
    let (mut t, mut w, c) = setup(Readers::TASK);
    t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    t.vacate_consumer(&mut w, A);
    for _ in 0..STUCK_POLLS / 2 {
        t.sweep(&mut w, &c);
    }
    t.add(&mut w, A, 2, &row(0x1000, 1)).unwrap();
    t.vacate_consumer(&mut w, A);
    for _ in 0..STUCK_POLLS / 2 {
        t.sweep(&mut w, &c);
    }
    // the first row is stuck, the second waited only half the bound
    assert_eq!(t.quiet(A), Quiet::Wait);
}

#[test]
fn report_counts_each_state() {
    let (mut t, mut w, _) = setup(Readers::UI);
    t.add(&mut w, A, 1, &row(0, 0)).unwrap();
    t.add(&mut w, A, 2, &row(0, 0)).unwrap();
    t.hold_free(&mut w, 3, &row(0, 0)).unwrap();
    t.release(&mut w, at(0)).unwrap();
    let r = t.report();
    assert_eq!(
        (r.name, r.capacity, r.leased, r.held, r.retiring, r.stuck),
        (NAME, ROWS, 1, 1, 1, 0)
    );
}

#[test]
fn the_holder_stopping_vacates_every_row_and_waits_on_the_holder_and_its_consumers() {
    let (mut t, mut w, c) = setup(Readers::TASK);
    t.add(&mut w, A, 1, &row(0x1000, 1)).unwrap();
    t.hold(&mut w, at(1), 2, &row(0x2000, 2)).unwrap();
    assert_eq!(t.vacate_holder(&mut w), 2);
    assert_eq!(t.quiet(OWNER), Quiet::Wait);
    assert_eq!(t.quiet(A), Quiet::Wait);
    c.park(true);
    t.sweep(&mut w, &c);
    assert_eq!((t.quiet(OWNER), t.quiet(A)), (Quiet::Yes, Quiet::Yes));
    // a new holder may open the table
    assert_eq!(t.open(A), Ok(()));
}

#[test]
fn tables_of_the_image_are_found_by_name_and_driven_together() {
    let d1 = TableDesc::new(1, 2, 0, Readers::UI, &[4]).unwrap();
    let d2 = TableDesc::new(2, 2, 10, Readers::TASK, &[4]).unwrap();
    assert_eq!(
        PlatformTables::bind_all(&[d1, d1]).err(),
        Some(TableError::DuplicateName)
    );
    let mut ts = PlatformTables::bind_all(&[d1, d2]).unwrap();
    let (mut w, c) = (FakeRows::new(0), FakeClock::default());
    assert_eq!(ts.open(9, OWNER), Err(TableError::Missing));
    ts.open(1, OWNER).unwrap();
    ts.open(2, OWNER).unwrap();
    assert_eq!(ts.open(2, A), Err(TableError::Held));
    ts.table_mut(1)
        .unwrap()
        .add(&mut w, A, 1, &[0, 0, 0, 1])
        .unwrap();
    ts.table_mut(2)
        .unwrap()
        .add(&mut w, A, 1, &[0, 0, 0, 1])
        .unwrap();
    assert_eq!(ts.vacate_consumer(&mut w, A), 2);
    // the UI table is idle at once, the task table waits for the park
    assert_eq!(ts.sweep(&mut w, &c), 1);
    assert_eq!(ts.quiet(A), Quiet::Wait);
    c.park(true);
    assert_eq!(ts.sweep(&mut w, &c), 1);
    assert_eq!(ts.quiet(A), Quiet::Yes);
    assert_eq!(ts.vacate_holder(&mut w, B), 0);
    assert_eq!(ts.vacate_holder(&mut w, OWNER), 0);
    assert_eq!(ts.report().map(|r| r.capacity).sum::<u16>(), 4);
}
