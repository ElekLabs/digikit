use super::*;
use dkrt_tables::{PlatformTables, Quiet, TableError, ROW_BYTES, STUCK_POLLS};

const C: PackageId = PackageId(4);

#[test]
fn t3_after_vacate_no_column_points_into_the_consumers_range_and_after_stop_none_into_the_owners() {
    let (mut t, mut w, clock) = setup(Readers::UI);
    let consumer = 0x0010_0000..0x0011_0000;
    let owner = 0x0020_0000..0x0021_0000;
    t.add(&mut w, OWNER, A, 1, &row(0x0010_0040, 1)).unwrap();
    // a consumer's row whose names point into the service: the free row is vacant, not the service's pointer
    t.add(&mut w, OWNER, A, 2, &row(0x0020_0080, 2)).unwrap();
    t.hold(&mut w, OWNER, at(2), 3, &row(0x0020_0010, 3))
        .unwrap();
    t.add(&mut w, OWNER, B, 4, &row(0x0020_0020, 4)).unwrap();
    assert_eq!(w.words_in(t.desc(), consumer.clone()), 1);
    assert_eq!(w.words_in(t.desc(), owner.clone()), 3);
    assert_eq!(t.vacate_consumer(&mut w, A), 2);
    assert_eq!(w.words_in(t.desc(), consumer), 0);
    assert_eq!(w.words_in(t.desc(), owner.clone()), 2);
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 2);
    assert_eq!(w.words_in(t.desc(), owner), 0);
    assert!((0..ROWS).all(|r| w.is_vacant(t.desc(), r)));
    assert_eq!(t.row_of(3), None);
}

#[test]
fn vacating_twice_vacates_a_row_once() {
    let (mut t, mut w, clock) = setup(Readers::UI);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    assert_eq!(t.vacate_consumer(&mut w, A), 1);
    assert_eq!(t.vacate_consumer(&mut w, A), 0);
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 0);
    t.hold_free(&mut w, OWNER, 2, &row(0x1000, 1)).unwrap();
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 1);
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 0);
    assert_eq!(
        w.log()
            .iter()
            .filter(|x| matches!(x, crate::Write::Vacate { .. }))
            .count(),
        2
    );
}

#[test]
fn t4_a_modules_rows_are_free_at_once_and_it_is_quiet_with_no_wait() {
    let (mut t, mut w, clock) = setup(Readers::TASK | Readers::UI);
    for k in 0..ROWS {
        t.add(&mut w, OWNER, A, k as u32, &row(0x1000, 1)).unwrap();
    }
    t.vacate_consumer(&mut w, A);
    assert_eq!(t.quiet(A), Quiet::Yes);
    assert_eq!(t.sweep(&mut w, &clock), 0);
    assert_eq!(t.add(&mut w, OWNER, B, 50, &row(0x2000, 2)), Ok(at(0)));
}

#[test]
fn t4_a_services_rows_wait_out_the_grace_of_a_table_a_task_reads() {
    let (mut t, mut w, clock) = setup(Readers::TASK | Readers::UI);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    t.hold(&mut w, OWNER, at(1), 2, &row(0x2000, 2)).unwrap();
    t.add(&mut w, C, B, 3, &row(0x3000, 3)).unwrap();
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 2);
    // the vacant values are in at once; the rows are not usable and the service is not quiet
    assert!(w.is_vacant(t.desc(), 0) && w.is_vacant(t.desc(), 1));
    assert_eq!((t.report().retiring, t.report().leased), (2, 1));
    assert_eq!(t.quiet(OWNER), Quiet::Wait);
    assert_eq!(t.quiet(C), Quiet::Yes);
    assert_eq!(t.add(&mut w, C, B, 50, &row(0, 0)), Ok(at(3)));
    assert_eq!(t.add(&mut w, C, B, 51, &row(0, 0)), Err(TableError::Full));
    clock.pass(GRACE as u32 - 1);
    assert_eq!(t.sweep(&mut w, &clock), 0);
    assert_eq!(t.quiet(OWNER), Quiet::Wait);
    clock.pass(1);
    assert_eq!(t.sweep(&mut w, &clock), 2);
    assert_eq!(t.quiet(OWNER), Quiet::Yes);
    assert_eq!(t.add(&mut w, C, B, 51, &row(0, 0)), Ok(at(0)));
}

#[test]
fn t4_a_services_rows_in_a_table_no_task_reads_are_free_at_once() {
    let (mut t, mut w, clock) = setup(Readers::UI | Readers::IRQ);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 1);
    assert_eq!(t.report().retiring, 0);
    assert_eq!(t.quiet(OWNER), Quiet::Yes);
    assert_eq!(t.add(&mut w, C, B, 9, &row(0x2000, 2)), Ok(at(0)));
}

#[test]
fn a_vacate_that_is_not_settled_keeps_the_row_retiring_until_it_is() {
    let (mut t, mut w, clock) = setup(Readers::UI | Readers::IRQ);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    w.settle_after(t.desc(), 0, 2);
    assert_eq!(t.remove_owner(&mut w, &clock, OWNER), 1);
    assert_eq!(t.quiet(OWNER), Quiet::Wait);
    assert_eq!(t.sweep(&mut w, &clock), 0);
    assert_eq!(t.sweep(&mut w, &clock), 1);
    assert_eq!(t.quiet(OWNER), Quiet::Yes);
}

#[test]
fn k1_a_row_that_never_settles_is_stuck_after_the_bound_and_never_reused() {
    let (mut t, mut w, clock) = setup(Readers::TASK);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    w.settle_after(t.desc(), 0, usize::MAX);
    t.remove_owner(&mut w, &clock, OWNER);
    for _ in 0..STUCK_POLLS - 1 {
        clock.pass(1);
        t.sweep(&mut w, &clock);
        assert_eq!(t.quiet(OWNER), Quiet::Wait);
    }
    clock.pass(1);
    t.sweep(&mut w, &clock);
    assert_eq!(t.quiet(OWNER), Quiet::Stuck);
    let r = t.report();
    assert_eq!((r.retiring, r.stuck), (0, 1));
    // the pool is one row lower for good
    for k in 0..ROWS - 1 {
        t.add(&mut w, C, B, 10 + k as u32, &row(0, 0)).unwrap();
    }
    assert_eq!(t.add(&mut w, C, B, 99, &row(0, 0)), Err(TableError::Full));
    // the package is gone: its id is free to name another package
    assert_eq!(t.abandon(OWNER), 1);
    assert_eq!(t.quiet(OWNER), Quiet::Yes);
    assert_eq!(t.report().stuck, 1);
}

#[test]
fn a_row_still_retiring_makes_the_service_wait_not_stuck() {
    let (mut t, mut w, clock) = setup(Readers::TASK);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    w.settle_after(t.desc(), 0, usize::MAX);
    t.remove_owner(&mut w, &clock, OWNER);
    clock.pass(STUCK_POLLS as u32 / 2);
    t.add(&mut w, OWNER, A, 2, &row(0x1000, 1)).unwrap();
    w.settle_after(t.desc(), 1, usize::MAX);
    t.remove_owner(&mut w, &clock, OWNER);
    clock.pass(STUCK_POLLS as u32 / 2);
    t.sweep(&mut w, &clock);
    // the first row is stuck, the second waited only half the bound
    assert_eq!((t.report().stuck, t.report().retiring), (1, 1));
    assert_eq!(t.quiet(OWNER), Quiet::Wait);
}

#[test]
fn report_counts_each_state() {
    let (mut t, mut w, clock) = setup(Readers::TASK);
    t.add(&mut w, OWNER, A, 1, &row(0, 0)).unwrap();
    t.add(&mut w, C, A, 2, &row(0, 0)).unwrap();
    t.hold_free(&mut w, OWNER, 3, &row(0, 0)).unwrap();
    t.remove_owner(&mut w, &clock, C);
    let r = t.report();
    assert_eq!(
        (r.name, r.capacity, r.leased, r.held, r.retiring, r.stuck),
        (NAME, ROWS, 1, 1, 1, 0)
    );
}

#[test]
fn tables_of_the_image_are_found_by_name_and_driven_together() {
    let d1 = TableDesc::new(1, 2, 0, Readers::UI, 0, 0, &[4]).unwrap();
    let d2 = TableDesc::new(2, 2, 10, Readers::TASK, 0, GRACE, &[4]).unwrap();
    assert_eq!(
        PlatformTables::bind_all([(d1, block(2)), (d1, block(2))]).err(),
        Some(TableError::DuplicateName)
    );
    assert_eq!(
        PlatformTables::bind_all([(d1, block(1))]).err(),
        Some(TableError::Size)
    );
    assert_eq!(ROW_BYTES, 12);
    let mut ts = PlatformTables::bind_all([(d1, block(2)), (d2, block(2))]).unwrap();
    let (mut w, clock) = (FakeRows::new(0), FakeClock::default());
    assert!(ts.table(9).is_none());
    for name in [1, 2] {
        let t = ts.table_mut(name).unwrap();
        t.add(&mut w, OWNER, A, 1, &[0, 0, 0, 1]).unwrap();
        t.add(&mut w, OWNER, B, 2, &[0, 0, 0, 1]).unwrap();
    }
    // a module's rows are free in every table at once
    assert_eq!(ts.vacate_consumer(&mut w, A), 2);
    assert_eq!(ts.quiet(A), Quiet::Yes);
    // the service's rows: free at once in the UI table, after the grace in the task table
    assert_eq!(ts.remove_owner(&mut w, &clock, OWNER), 2);
    assert_eq!(ts.quiet(OWNER), Quiet::Wait);
    clock.pass(GRACE as u32);
    assert_eq!(ts.sweep(&mut w, &clock), 1);
    assert_eq!(ts.quiet(OWNER), Quiet::Yes);
    assert_eq!(ts.report().map(|r| r.capacity).sum::<u16>(), 4);
}
