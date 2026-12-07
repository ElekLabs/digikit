use super::*;
use crate::plan::Reason;
use dkrt_sdk::*;

#[test]
fn every_row_starts_selected_and_a_row_past_the_table_is_none() {
    let rows = BootRows::new();
    for k in 0..BOOT_ROWS {
        assert_eq!(rows.row(k).map(|r| r.state()), Some(STATE_SELECTED));
    }
    assert!(rows.row(BOOT_ROWS).is_none());
}

#[test]
fn the_loop_moves_one_row_at_a_time() {
    let mut rows = BootRows::new();
    assert!(rows.planned(0, Verdict::Accepted));
    assert!(rows.planned(1, Verdict::Refused(Reason::NeedVersion)));
    assert!(rows.init(0));
    assert!(rows.finished(0, LOADING));
    let states = [0, 1, 2].map(|k| rows.row(k).unwrap().state());
    assert_eq!(states, [STATE_DSP_LOADING, STATE_REFUSED, STATE_SELECTED]);
}

#[test]
fn an_index_outside_the_table_changes_nothing() {
    let mut rows = BootRows::new();
    assert!(!rows.planned(BOOT_ROWS, Verdict::Accepted));
    assert!(!rows.init(BOOT_ROWS));
    assert!(!rows.finished(BOOT_ROWS, OK));
}
