use super::*;
use crate::Write;
use dkrt_tables::TableError;

#[test]
fn t1_add_fills_the_first_free_rows_to_full_and_refuses_a_duplicate_key() {
    let (mut t, mut w, _) = setup(Readers::UI);
    for k in 0..ROWS {
        assert_eq!(
            t.add(&mut w, OWNER, A, 100 + k as u32, &row(0x1000, k as u8)),
            Ok(at(k))
        );
    }
    assert_eq!(
        t.add(&mut w, OWNER, A, 200, &row(0, 0)),
        Err(TableError::Full)
    );
    assert_eq!(
        t.add_at(&mut w, OWNER, at(0), B, 300, &row(0, 0)),
        Err(TableError::Busy)
    );
    let (mut t, mut w, _) = setup(Readers::UI);
    t.add(&mut w, OWNER, A, 5, &row(0x1000, 1)).unwrap();
    assert_eq!(
        t.add(&mut w, OWNER, B, 5, &row(0x2000, 2)),
        Err(TableError::Exists)
    );
    assert_eq!(t.row_of(5), Some(at(0)));
    assert_eq!(t.consumer_of(at(0)), A.0 + 1);
}

#[test]
fn t1_add_at_puts_the_saved_number_back_over_unload_and_load() {
    let (mut t, mut w, _) = setup(Readers::TASK | Readers::UI);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    t.add(&mut w, OWNER, A, 2, &row(0x1100, 2)).unwrap();
    assert_eq!(t.vacate_consumer(&mut w, A), 2);
    // a module's rows are free at once, with no sweep and no wait, even for a table a task reads
    assert_eq!(t.report().retiring, 0);
    // B takes the first free row meanwhile; the saved number 2 is still there for A's new copy
    assert_eq!(t.add(&mut w, OWNER, B, 9, &row(0x3000, 9)), Ok(at(0)));
    assert_eq!(
        t.add_at(&mut w, OWNER, at(1), PackageId(4), 2, &row(0x4000, 4)),
        Ok(())
    );
    assert_eq!(t.row_of(2), Some(at(1)));
    assert_eq!(w.row(t.desc(), 1), row(0x4000, 4));
}

#[test]
fn t2_a_held_row_survives_consumer_removal() {
    let (mut t, mut w, _) = setup(Readers::UI);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    t.park(&mut w, at(0), &row(0xdead_0000, 0xaa)).unwrap();
    // parked at once: the consumer left the row
    assert_eq!(t.consumer_of(at(0)), 0);
    t.add(&mut w, OWNER, A, 2, &row(0x1100, 2)).unwrap();
    t.vacate_consumer(&mut w, A);
    assert_eq!(w.row(t.desc(), 0), row(0xdead_0000, 0xaa));
    assert_eq!(t.row_of(1), Some(at(0)));
    assert_eq!(t.report().held, 1);
    // and the parked row is a free number for the next consumer of the same key: no sweep between
    assert_eq!(
        t.add_at(&mut w, OWNER, at(0), B, 1, &row(0x2000, 2)),
        Ok(())
    );
}

#[test]
fn t2_a_held_row_is_taken_over_by_its_owner_with_no_vacant_state_between() {
    let (mut t, mut w, _) = setup(Readers::UI);
    t.hold(&mut w, OWNER, at(2), 7, &row(0xdead_0000, 0xaa))
        .unwrap();
    assert_eq!(
        t.add(&mut w, OWNER, A, 7, &row(0, 0)),
        Err(TableError::Exists)
    );
    // a row records the service that wrote it: another service cannot take it over
    assert_eq!(
        t.add_at(&mut w, A, at(2), B, 7, &row(0, 0)),
        Err(TableError::Busy)
    );
    w.clear_log();
    t.add_at(&mut w, OWNER, at(2), A, 7, &row(0x5000, 5))
        .unwrap();
    // the second column was written first, the pointer word last, and nothing vacated the row
    assert_eq!(
        w.log(),
        [
            Write::Fill { row: 2, column: 1 },
            Write::Fill { row: 2, column: 0 }
        ]
    );
    assert_eq!(t.consumer_of(at(2)), A.0 + 1);
    t.vacate_consumer(&mut w, A);
    assert!(w.is_vacant(t.desc(), 2));
}

#[test]
fn t2_release_frees_a_held_row_at_once() {
    let (mut t, mut w, _) = setup(Readers::UI);
    let n = t.hold_free(&mut w, OWNER, 3, &row(0x6000, 6)).unwrap();
    assert_eq!(n, at(0));
    assert_eq!(
        t.hold(&mut w, OWNER, at(0), 4, &row(0, 0)),
        Err(TableError::Busy)
    );
    t.release(&mut w, n).unwrap();
    assert!(w.is_vacant(t.desc(), 0));
    assert_eq!(t.row_of(3), None);
    assert_eq!(t.report().retiring, 0);
    assert_eq!(t.add(&mut w, OWNER, A, 8, &row(0x7000, 7)), Ok(at(0)));
}

#[test]
fn t6_a_fill_writes_the_last_column_first_and_a_vacate_hides_the_whole_row_in_one_write() {
    let (mut t, mut w, _) = setup(Readers::UI);
    t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    assert_eq!(
        w.log(),
        [
            Write::Fill { row: 0, column: 1 },
            Write::Fill { row: 0, column: 0 }
        ]
    );
    w.clear_log();
    t.put(&mut w, at(0), 1, &[9, 9]).unwrap();
    t.vacate_consumer(&mut w, A);
    assert_eq!(
        w.log(),
        [Write::Fill { row: 0, column: 1 }, Write::Vacate { row: 0 }]
    );
}

#[test]
fn put_rewrites_one_column_of_a_live_row_only() {
    let (mut t, mut w, _) = setup(Readers::UI);
    let n = t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)).unwrap();
    t.put(&mut w, n, 1, &[9, 9]).unwrap();
    assert_eq!(w.row(t.desc(), 0), row(0x1000, 9));
    assert_eq!(t.put(&mut w, n, 1, &[9]), Err(TableError::Size));
    assert_eq!(t.put(&mut w, n, 2, &[9, 9]), Err(TableError::Column));
    assert_eq!(t.put(&mut w, at(1), 1, &[9, 9]), Err(TableError::NotLive));
    assert_eq!(t.put(&mut w, at(ROWS), 1, &[9, 9]), Err(TableError::Range));
    assert_eq!(
        t.put(&mut w, RowId(FIRST - 1), 1, &[9, 9]),
        Err(TableError::Range)
    );
}

#[test]
fn a_bad_call_writes_nothing_and_changes_no_row() {
    let (mut t, mut w, _) = setup(Readers::UI);
    assert_eq!(t.add(&mut w, OWNER, A, 1, &[0; 5]), Err(TableError::Size));
    w.fail_fills(1);
    assert_eq!(
        t.add(&mut w, OWNER, A, 1, &row(0x1000, 1)),
        Err(TableError::Write)
    );
    assert_eq!(t.row_of(1), None);
    assert_eq!(t.report().leased, 0);
    assert_eq!(t.park(&mut w, at(0), &row(0, 0)), Err(TableError::NotLive));
    assert_eq!(t.release(&mut w, at(0)), Err(TableError::NotLive));
}

#[test]
fn read_gives_a_column_back_through_the_table_a_free_row_as_its_vacant_value() {
    let (mut t, mut w, _) = setup(Readers::UI);
    t.add(&mut w, OWNER, A, 1, &row(0x1234_5678, 7)).unwrap();
    let mut word = [0u8; 4];
    t.read(&w, at(0), 0, &mut word).unwrap();
    assert_eq!(word, 0x1234_5678u32.to_be_bytes());
    let mut tag = [0u8; 2];
    t.read(&w, at(0), 1, &mut tag).unwrap();
    assert_eq!(tag, row(0, 7)[4..]);
    // a prefix of a column is read too
    let mut first = [0u8; 2];
    t.read(&w, at(0), 0, &mut first).unwrap();
    assert_eq!(first, [0x12, 0x34]);
    // a free row reads as the vacant value, a vacated one too
    t.read(&w, at(1), 0, &mut word).unwrap();
    assert_eq!(word, [0xee; 4]);
    t.vacate_consumer(&mut w, A);
    t.read(&w, at(0), 0, &mut word).unwrap();
    assert_eq!(word, [0xee; 4]);
}

#[test]
fn read_refuses_a_row_outside_the_table_a_missing_column_and_a_buffer_longer_than_the_column() {
    let (t, w, _) = setup(Readers::UI);
    let mut word = [0u8; 4];
    assert_eq!(
        t.read(&w, RowId(FIRST + ROWS), 0, &mut word),
        Err(TableError::Range)
    );
    assert_eq!(t.read(&w, at(0), 2, &mut word), Err(TableError::Column));
    assert_eq!(t.read(&w, at(0), 0, &mut [0u8; 5]), Err(TableError::Size));
    assert_eq!(word, [0; 4], "nothing was read");
}
