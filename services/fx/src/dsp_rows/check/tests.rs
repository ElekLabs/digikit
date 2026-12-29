use super::*;
use crate::effects::{Effects, ModuleOwner};
use dkrt_abi::dsp::MAX_FX;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::TableFault;

fn used(recs: &[usize]) -> RecordMask {
    let mut m = RecordMask::EMPTY;
    for &r in recs {
        m.insert(r);
    }
    m
}

/// The module records past the eighth are as good as the first: an effect row held by record 40 agrees with the used set that holds it, and the table check names record 40 and the
/// row when the set lacks it.
#[test]
fn a_row_of_a_module_past_the_eighth_agrees_with_the_used_set_that_holds_it() {
    let mut e: Effects = unsafe { core::mem::zeroed() };
    e.claim(ModuleOwner::of_record(2).unwrap(), 1, MAX_FX);
    e.claim(ModuleOwner::of_record(40).unwrap(), 1, MAX_FX);
    let mut out = TableFault::default();
    assert_eq!(table_check(&e, &used(&[2, 40]), &mut out), 0);
}

#[test]
fn an_owner_past_the_eighth_that_is_not_used_is_named_by_its_record() {
    // record 2 holds row 0 and is used; record 40 holds row 1 and is not: the fault word carries the row's index
    let mut e: Effects = unsafe { core::mem::zeroed() };
    e.claim(ModuleOwner::of_record(2).unwrap(), 1, MAX_FX);
    e.claim(ModuleOwner::of_record(40).unwrap(), 1, MAX_FX);
    let mut out = TableFault::default();
    assert_eq!(table_check(&e, &used(&[2]), &mut out), 1);
    assert_eq!((out.module, out.a, out.b), (40, 0x400 | 1, 41));
}
