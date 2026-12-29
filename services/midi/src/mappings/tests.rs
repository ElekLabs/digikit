use super::store::SAVED_LEN;
use super::*;
use dkrt_sdk::{E_RUNTIME, E_TABLE_FULL};
use dkrt_test_support::FakeCore;
use std::boxed::Box;

fn stock(cc: u8, track: u8, code: u16) -> Mapping {
    Mapping {
        channel: 2,
        cc,
        track,
        target: STOCK,
        from: 0,
        to: 127,
        code,
        param: TargetId::new(0xbeef, 0),
    }
}

fn module(cc: u8, item: u32) -> Mapping {
    Mapping {
        target: MODULE,
        code: 0,
        param: TargetId::new(0x1122_3344, item),
        ..stock(cc, 16, 0)
    }
}

fn loaded(core: &FakeCore) -> &'static Mappings {
    let mappings = Box::leak(Box::new(Mappings::new()));
    // SAFETY: one thread
    assert_eq!(unsafe { mappings.load(core) }, Ok(()));
    mappings
}

#[test]
fn a_saved_record_reads_back_after_a_restart_and_is_dead() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    // SAFETY: one thread
    unsafe {
        assert_eq!(mappings.save(&core, &stock(20, 0, 36)), Ok(0));
        assert_eq!(mappings.save(&core, &module(127, 7)), Ok(1));
    }
    let again = loaded(&core);
    assert_eq!(*again.record(0), stock(20, 0, 36));
    assert_eq!(*again.record(1), module(127, 7));
    assert_eq!((again.top(), again.live(0), again.live(1)), (2, 0, 0));
    assert_eq!(core.settings.borrow()[0].1.len(), SAVED_LEN);
}

#[test]
fn the_same_source_track_and_knob_takes_its_slot_again_and_delete_frees_it() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    let wider = Mapping {
        to: 64,
        ..stock(20, 0, 36)
    };
    // SAFETY: one thread
    unsafe {
        assert_eq!(mappings.save(&core, &stock(20, 0, 36)), Ok(0));
        assert_eq!(mappings.save(&core, &stock(20, 0, 36)), Ok(0));
        assert_eq!(mappings.save(&core, &stock(20, 1, 36)), Ok(1));
        assert_eq!(mappings.save(&core, &wider), Ok(0));
        assert_eq!(mappings.save(&core, &module(20, 1)), Ok(2));
        assert_eq!(mappings.save(&core, &module(20, 2)), Ok(3), "another knob");
        assert_eq!(*mappings.record(0), wider);
        for slot in [0, 0, 1, 2, 3] {
            assert_eq!(mappings.delete(&core, slot), Ok(()));
        }
    }
    assert!((0..SLOTS).all(|k| mappings.record(k).target == EMPTY));
}

#[test]
fn a_full_table_refuses_one_more() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    // SAFETY: one thread
    unsafe {
        for k in 0..SLOTS {
            assert_eq!(mappings.save(&core, &stock(k as u8, 0, 36)), Ok(k));
        }
        assert_eq!(mappings.save(&core, &stock(100, 0, 36)), Err(E_TABLE_FULL));
    }
}

#[test]
fn a_store_that_refuses_leaves_the_slot_as_it_was() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    // SAFETY: one thread
    unsafe { mappings.save(&core, &stock(20, 0, 36)) }.unwrap();
    let live = Mappings::word(36, ANY_MACHINE);
    mappings.set_live(0, live);
    core.put_result.set(dkrt_sdk::proto::E_SET_FULL);
    // SAFETY: one thread
    unsafe {
        assert!(mappings.delete(&core, 0).is_err());
        assert!(mappings.save(&core, &stock(21, 0, 36)).is_err());
    }
    assert_eq!(*mappings.record(0), stock(20, 0, 36));
    assert_eq!((mappings.live(0), mappings.record(1).target), (live, EMPTY));
}

#[test]
fn a_later_version_is_not_used_and_stays_in_the_store() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    let mut newer = std::vec![0u8; SAVED_LEN];
    newer[16 * 5 + 3] = 0x11;
    for later in [newer, std::vec![1; SAVED_LEN + 16], std::vec![1; 32]] {
        core.settings.borrow_mut().clear();
        core.settings
            .borrow_mut()
            .push((b"midi.map".to_vec(), later.clone()));
        // SAFETY: one thread
        assert_eq!(unsafe { mappings.load(&core) }, Err(E_RUNTIME));
        assert_eq!(mappings.top(), 0);
        assert_eq!(core.settings.borrow()[0].1, later);
    }
}

#[test]
fn module_knobs_die_and_stock_knobs_stay() {
    let core = FakeCore::new();
    let mappings = loaded(&core);
    // SAFETY: one thread
    unsafe {
        mappings.save(&core, &stock(20, 0, 36)).unwrap();
        mappings.save(&core, &module(21, 1)).unwrap();
    }
    let live = Mappings::word(300, 16);
    mappings.set_live(0, live);
    mappings.set_live(1, live);
    mappings.kill_modules();
    assert_eq!((mappings.live(0), mappings.live(1)), (live, 0));
    assert_eq!(Mappings::word(512, 0), 0, "a code that does not fit");
}
