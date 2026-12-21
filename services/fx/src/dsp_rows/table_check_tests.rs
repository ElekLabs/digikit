use super::*;
use crate::dsp_rows::fx_rows::{frows, reset};
use crate::test_lock::hold;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::TableFault;

/// The module records past the eighth are as good as the first: an effect row owned by record 40 agrees with the used set that holds it, and the table check names record 40 when the
/// set lacks it or the module loses the row's bit.
fn own(rec: usize, row: usize) {
    let r = frows();
    r.fx_owner[row] = rec as u8 + 1;
    r.mod_fx[rec] |= 1 << row;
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
    own(40, 1);
    own(2, 0);
    let mut out = TableFault::default();
    assert_eq!(unsafe { table_check(&used(&[2, 40]), &mut out) }, 0);
}

#[test]
fn an_owner_past_the_eighth_that_is_not_used_is_named_by_its_record() {
    let _g = hold();
    reset();
    own(40, 1);
    let mut out = TableFault::default();
    assert_eq!(unsafe { table_check(&used(&[2]), &mut out) }, 1);
    assert_eq!((out.module, out.a, out.b), (40, 0x400 | 1, 41));
}

#[test]
fn a_bit_of_a_module_past_the_eighth_without_the_owner_is_named_by_its_record() {
    let _g = hold();
    reset();
    own(40, 1);
    frows().fx_owner[1] = 0;
    let mut out = TableFault::default();
    assert_eq!(unsafe { table_check(&used(&[40]), &mut out) }, 2);
    assert_eq!(out.module, 40);
}
