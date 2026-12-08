use super::*;

fn table(byte: u8, len: usize) -> Vec<u8> {
    vec![byte; len]
}

#[test]
fn a_row_holds_the_table_kept_and_an_empty_row_none() {
    let mut t = HeaderTables::NEW;
    assert!(!t.is_kept(2) && t.table(2).is_empty());
    t.keep(2, &table(7, 40));
    assert!(t.is_kept(2));
    assert_eq!(t.table(2), &table(7, 40)[..]);
    assert!(
        t.table(BOOT_ROWS).is_empty() && !t.is_kept(BOOT_ROWS),
        "out of range"
    );
}

#[test]
fn a_reload_check_overwrites_a_row_and_the_old_table_comes_back() {
    let mut t = HeaderTables::NEW;
    t.keep(1, &table(1, 30));
    t.set_accepted(1, true);
    let old = t.snapshot(1);
    t.keep(1, &table(9, TABLE_MAX));
    assert_eq!(t.table(1).len(), TABLE_MAX);
    t.restore(1, old);
    assert_eq!(t.table(1), &table(1, 30)[..]);
    assert!(t.is_accepted(1), "the acceptance is not the table's");
    let lent = t.replace(1, &table(5, 4));
    assert_eq!(t.table(1), &table(5, 4)[..]);
    t.restore(1, lent);
    assert_eq!(t.table(1), &table(1, 30)[..]);
}

#[test]
fn forgetting_clears_the_tables_and_the_acceptance() {
    let mut t = HeaderTables::NEW;
    t.keep(0, &table(1, 8));
    t.set_accepted(0, true);
    t.forget();
    assert!(!t.is_kept(0) && !t.is_accepted(0));
}

#[test]
fn the_boot_accepts_the_admitted_rows_among_the_first_n_and_only_those_reach_the_services() {
    let mut t = HeaderTables::NEW;
    for k in 0..3 {
        t.keep(k, &table(k as u8 + 1, 16));
    }
    let mut admitted = [false; BOOT_ROWS];
    admitted[0] = true;
    admitted[2] = true;
    admitted[5] = true;
    t.accept_admitted(&admitted, 3);
    assert_eq!(
        (0..BOOT_ROWS)
            .filter(|&k| t.is_accepted(k))
            .collect::<Vec<_>>(),
        [0, 2],
        "row 5 is beyond the count"
    );
    let mut backing = dkrt_test_support::SettleBacking::new();
    let sel = unsafe { t.settle_ctx(3, backing.lists_ptr()) };
    assert_eq!(sel.count, 3);
}

#[test]
fn a_live_settle_counts_up_to_the_last_live_row() {
    let mut t = HeaderTables::NEW;
    t.keep(4, &table(4, 16));
    let mut live = [false; BOOT_ROWS];
    live[4] = true;
    let mut backing = dkrt_test_support::SettleBacking::new();
    assert_eq!(
        unsafe { t.live_settle_ctx(&live, backing.lists_ptr()) }.count,
        5
    );
    assert_eq!(
        unsafe { t.live_settle_ctx(&[false; BOOT_ROWS], backing.lists_ptr()) }.count,
        0
    );
}
