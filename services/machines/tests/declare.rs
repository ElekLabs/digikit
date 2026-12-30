//! What `Collection::declare` marks and refuses, past what the lowering tests (`collection.rs`) and the check of the tables (`packages/module-tables`) say.
mod declared;

use declared::{collection, declare, declared, Module};
use dkrt_svc_machines::declared::*;
use dkrt_svc_rows::Carver;
use dkrt_test_support::load_scratch;

const DT2: Profile = Profile {
    device: 1,
    pages: false,
    slot_base: 0,
    clone_of: 0,
    level: 10,
    own_dsp: false,
    tune_code: 0xca,
    tune_slot: 0,
    level_code: 0xd1,
    level_knob: 7,
    sample_code: 0xcd,
    sample_knob: 3,
    nslots: 6,
    slots: [1, 2, 4, 5, 6, 7, 0, 0],
    tpl: [0xcc, 0xd1, 0x47, 0x32, 0xca, 0xcb],
};
const NO_LFO: u16 = dkrt_sdk::declaration::PARAMETER_FLAG_NO_LFO as u16;

/// Two machines, the knobs of the second between the two of the first in the table.
fn two_machines() -> Module {
    let mut d = Module::new();
    let a = d.machine("A", "A");
    let b = d.machine("B", "B");
    d.knob(a, "One", "ONE", 0);
    d.knob(b, "Two", "TWO", 0);
    d.knob(a, "Three", "THREE", 0);
    d
}

#[test]
fn a_parameter_that_says_no_lfo_is_marked_for_apply_in_file_order() {
    let mut d = two_machines();
    d.parameter(1).flags = NO_LFO;
    let b = declared(&d);
    let mut keys = dkrt_abi::keys::KeysCopy::empty();
    for i in 0..2 {
        keys.add_key(
            dkrt_sdk::records::SERVICE_MACHINE,
            dkrt_sdk::records::KIND_MACHINE,
            0x00ab_cd00 + i,
        )
        .expect("a key");
    }
    let mut plan = Plan::new();
    let mut size = dkrt_abi::service::RecordSink::measure();
    lower(&b, &DT2, &keys, &[true; MAX_M], 0, &mut size, &mut plan).expect("lowers");
    let args = apply_args(&b, &DT2, &plan);
    let marked: Vec<usize> = (0..args.no_lfo.len()).filter(|&i| args.no_lfo[i]).collect();
    // the file order is machine by machine
    assert_eq!(marked, [2]);
}

#[test]
fn a_declaration_larger_than_the_room_of_the_header_is_refused() {
    let mut b = collection();
    let size = CollectionSize {
        machines: 1,
        pages: 8,
        params: 1,
    };
    // SAFETY: the block is leaked and `size.bytes()` long
    *b = unsafe {
        size.lay(&mut Carver::over_raw(
            load_scratch(size.bytes()).as_mut_ptr(),
            size.bytes(),
        ))
    };
    assert_eq!(declare(&mut b, &two_machines()), Err(dkrt_sdk::E_DECL_USES));
    assert!(b.is_empty(), "a refused fill leaves nothing behind");
    assert_eq!(declare(&mut b, &two_machines()), Err(dkrt_sdk::E_DECL_USES));
}

#[test]
fn a_declared_range_outside_the_knob_word_is_refused() {
    // a knob on the tune slot takes the stock row's range, so the lowering alone would not see this
    for (min, max) in [(-1, 127 << 8), (0, (127 << 8) + 1)] {
        let mut d = Module::new();
        let m = d.machine("A", "A");
        let tune = d.knob(m, "Tune", "TUNE", 64);
        d.parameter(tune).role = 1;
        d.parameter(tune).min = min;
        d.parameter(tune).max = max;
        assert_eq!(
            declare(&mut collection(), &d),
            Err(dkrt_sdk::E_FORMAT),
            "{min} .. {max}"
        );
    }
}
