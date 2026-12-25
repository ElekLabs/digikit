use super::*;
use crate::voices::voice_rows::{reset, vrows};
use std::sync::{Mutex, MutexGuard};

/// The tests set the voice rows, a static of the service: one at a time.
static LOCK: Mutex<()> = Mutex::new(());

fn hold() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The module records past the eighth are as good as the first: a voice row owned by record 40 agrees with the used set that holds it, and the table check names record 40 when the
/// set lacks it or the row loses its owner.
fn own(rec: usize, row: usize) {
    let r = vrows();
    r.row_owner[row] = rec as u8 + 1;
    r.mod_rows[rec] |= 1 << row;
}

fn used(recs: &[usize]) -> RecordMask {
    let mut m = RecordMask::EMPTY;
    for &r in recs {
        m.insert(r);
    }
    m
}

#[test]
fn a_row_of_a_module_past_the_eighth_agrees_with_the_used_set_that_holds_it() {
    let _g = hold();
    reset();
    own(40, 3);
    own(2, 5);
    let mut out = TableFault::default();
    assert_eq!(unsafe { table_check(&used(&[2, 40]), &mut out) }, 0);
}

#[test]
fn an_owner_past_the_eighth_that_is_not_used_is_named_by_its_record() {
    let _g = hold();
    reset();
    own(40, 3);
    let mut out = TableFault::default();
    assert_eq!(unsafe { table_check(&used(&[2]), &mut out) }, 1);
    assert_eq!((out.module, out.a, out.b), (40, 3, 41));
}

#[test]
fn a_row_bit_of_a_module_past_the_eighth_without_the_owner_is_named_by_its_record() {
    let _g = hold();
    reset();
    own(40, 3);
    vrows().row_owner[3] = 0;
    let mut out = TableFault::default();
    assert_eq!(unsafe { table_check(&used(&[40]), &mut out) }, 2);
    assert_eq!(out.module, 40);
}
