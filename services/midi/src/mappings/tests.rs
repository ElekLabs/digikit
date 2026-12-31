use super::store::SAVED_LEN;
use super::*;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::profiles;
use dkrt_sdk::{E_RUNTIME, E_TABLE_FULL};
use dkrt_test_support::FakeCore;
use std::boxed::Box;

fn limits() -> &'static TrackLimits {
    TrackLimits::of(profiles::DT2.id).expect("a device")
}

fn stock(number: u16, track: u8, code: u16) -> Mapping {
    Mapping {
        number,
        source: CC << 4 | 2,
        target: STOCK << 5 | track,
        from: 0,
        to: 127,
        code,
        param: TargetId::new(0xbeef, 0),
    }
}

fn module(number: u16, item: u32) -> Mapping {
    Mapping {
        target: MODULE << 5 | 16,
        code: 0,
        param: TargetId::new(0x1122_3344, item),
        ..stock(number, 0, 0)
    }
}

fn loaded(core: &FakeCore) -> &'static Mappings {
    let mappings = Box::leak(Box::new(Mappings::new()));
    // SAFETY: one thread
    assert_eq!(unsafe { mappings.load(core) }, Ok(()));
    mappings
}

fn save(mappings: &Mappings, core: &FakeCore, m: &Mapping) -> Result<usize, i32> {
    // SAFETY: one thread
    unsafe { mappings.add(core, m, limits()) }
}

/// Delete the record that `slot` holds, as a caller that saw it now.
fn delete(mappings: &Mappings, core: &FakeCore, slot: usize) -> Result<(), i32> {
    let was = *mappings.record(slot);
    // SAFETY: one thread
    unsafe { mappings.delete(core, slot, &was) }
}

#[test]
fn a_saved_record_reads_back_after_a_restart_and_is_dead() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    assert_eq!(save(mappings, &core, &stock(20, 0, 36)), Ok(0));
    assert_eq!(save(mappings, &core, &module(127, 7)), Ok(1));
    let again = loaded(&core);
    assert_eq!(*again.record(0), stock(20, 0, 36));
    assert_eq!(*again.record(1), module(127, 7));
    assert_eq!((again.live(0), again.live(1)), (0, 0));
    assert_eq!(core.settings.borrow()[0].1.len(), SAVED_LEN);
}

#[test]
fn the_same_source_track_and_knob_is_one_mapping_and_delete_frees_it() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    let wider = Mapping {
        to: 64,
        ..stock(20, 0, 36)
    };
    for (m, slot) in [
        (stock(20, 0, 36), 0),
        (stock(20, 0, 36), 0),
        (stock(20, 1, 36), 1),
        (wider, 0),
        (module(20, 1), 2),
        // another knob
        (module(20, 2), 3),
    ] {
        assert_eq!(save(mappings, &core, &m), Ok(slot), "{m:?}");
    }
    assert_eq!(
        *mappings.record(0),
        stock(20, 0, 36),
        "added again: as it was"
    );
    for slot in [0, 0, 1, 2, 3] {
        assert_eq!(delete(mappings, &core, slot), Ok(()));
    }
    assert!((0..SLOTS).all(|k| *mappings.record(k) == Mapping::NONE));
}

#[test]
fn a_full_table_refuses_one_more() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    for k in 0..SLOTS {
        assert_eq!(save(mappings, &core, &stock(k as u16, 0, 36)), Ok(k));
    }
    let more = save(mappings, &core, &stock(100, 0, 36));
    assert_eq!(more, Err(E_TABLE_FULL));
}

#[test]
fn a_store_that_refuses_leaves_the_table_as_it_was() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    let (first, second) = (stock(20, 0, 36), stock(21, 0, 36));
    save(mappings, &core, &first).unwrap();
    save(mappings, &core, &second).unwrap();
    let live = Mappings::word(36, ANY_MACHINE);
    mappings.set_live(0, live);
    mappings.set_live(1, live);
    core.put_result.set(dkrt_sdk::proto::E_SET_FULL);
    assert!(delete(mappings, &core, 0).is_err());
    // SAFETY: one thread
    unsafe {
        assert!(save(mappings, &core, &stock(22, 0, 36)).is_err());
        let new = stock(23, 0, 36);
        assert!(mappings.change(&core, 0, &first, &new, limits()).is_err());
    }
    assert_eq!((*mappings.record(0), *mappings.record(1)), (first, second));
    assert_eq!((mappings.live(0), mappings.live(1)), (live, live));
    assert!(mappings.record(2).is_empty());
}

#[test]
fn a_value_of_another_length_is_not_used_and_stays_in_the_store() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    for other in [std::vec![1; SAVED_LEN + 16], std::vec![1; 32]] {
        core.settings.borrow_mut().clear();
        core.settings
            .borrow_mut()
            .push((b"midi.map".to_vec(), other.clone()));
        // SAFETY: one thread
        assert_eq!(unsafe { mappings.load(&core) }, Err(E_RUNTIME));
        assert!(mappings.record(0).is_empty());
        assert_eq!(core.settings.borrow()[0].1, other);
    }
}

#[test]
fn an_empty_slot_answers_no_message() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    // control change 0 on channel 1
    assert_eq!(mappings.next_of(0, CC << 4, 0), None);
}

#[test]
fn module_knobs_die_and_stock_knobs_stay() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    save(mappings, &core, &stock(20, 0, 36)).unwrap();
    save(mappings, &core, &module(21, 1)).unwrap();
    let live = Mappings::word(300, 16);
    mappings.set_live(0, live);
    mappings.set_live(1, live);
    assert!(mappings.kill_modules());
    assert!(!mappings.kill_modules());
    assert_eq!((mappings.live(0), mappings.live(1)), (live, 0));
    assert_eq!(Mappings::word(512, 0), 0, "a code that does not fit");
}
