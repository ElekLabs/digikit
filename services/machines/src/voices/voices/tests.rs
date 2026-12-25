//! Each verb of `Voices` on a fresh object, over a core with four voice rows.
use super::*;
use crate::type_numbers::{State, TypeNumbers};
use dkrt_abi::dsp::{FREE_TYPE, PLACEHOLDER_OWNER};
use dkrt_test_support::FakeCore;

/// A DT2 core with the DSP's voice registry (rows from 2, four of them).
fn core() -> FakeCore {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::DT2.id;
    core.set_dyndsp(0x1_0000, 2, 4);
    core
}

/// The owner and type of every row.
fn rows(v: &Voices) -> [(u8, u32); 4] {
    let i = v.rows().image();
    core::array::from_fn(|k| (i.row_owner[k], i.row_type[k]))
}

const FREE: (u8, u32) = (0, FREE_TYPE);

fn parked(t: u32) -> (u8, u32) {
    (PLACEHOLDER_OWNER, t)
}

#[test]
fn a_fresh_owner_has_every_row_free() {
    let v = Voices::new();
    assert_eq!(rows(&v), [FREE; 4]);
    assert_eq!(v.module_of_type(16), None);
    assert!(!v.has_voice_row(16) && !v.has_parked_row(16));
}

#[test]
fn parking_a_type_takes_one_free_row_once_and_is_no_modules() {
    let (core, mut v) = (core(), Voices::new());
    // SAFETY (here and below): the core gives the image's table
    unsafe {
        assert_eq!(v.park_missing(&core, 16), Some(true));
        assert_eq!(v.park_missing(&core, 16), Some(true));
    }
    assert_eq!(rows(&v), [parked(16), FREE, FREE, FREE]);
    assert!(v.has_voice_row(16) && v.has_parked_row(16));
    assert_eq!(v.module_of_type(16), None);
    assert_eq!(v.row_of(0, 16), None);
}

#[test]
fn a_park_the_dsp_refuses_leaves_the_rows_and_a_full_table_parks_nothing() {
    let (core, mut v) = (core(), Voices::new());
    core.link.borrow_mut().t.script.push_back(Some(92));
    unsafe {
        assert_eq!(v.park_missing(&core, 16), None);
        assert_eq!(rows(&v), [FREE; 4]);
        for t in 16..20 {
            assert_eq!(v.park_missing(&core, t), Some(true));
        }
        assert_eq!(v.park_missing(&core, 20), Some(false));
    }
}

#[test]
fn only_the_placeholders_of_numbers_the_map_does_not_hold_are_freed() {
    let (core, mut v) = (core(), Voices::new());
    let table = std::boxed::Box::leak(std::boxed::Box::new(State::new()));
    let numbers = TypeNumbers::new(table);
    unsafe {
        assert_eq!(v.park_missing(&core, 16), Some(true));
        core.link.borrow_mut().t.script.push_back(Some(92));
        v.free_placeholders(&core, &numbers);
        assert_eq!(rows(&v)[0], parked(16), "a refused write keeps the row");
        v.free_placeholders(&core, &numbers);
    }
    assert_eq!(rows(&v), [FREE; 4]);
}

#[test]
fn a_release_gives_back_the_rows_of_one_module() {
    let (core, mut v) = (core(), Voices::new());
    let mut image = v.rows().image();
    (image.row_owner[0], image.row_type[0], image.mod_rows[0]) = (1, 16, 1);
    (image.row_owner[1], image.row_type[1], image.mod_rows[1]) = (2, 17, 2);
    v.rows_mut().load(image);
    unsafe { v.release(&core, &RowTable::CLOSED, 0) };
    assert_eq!(rows(&v), [FREE, (2, 17), FREE, FREE]);
    assert_eq!(v.rows().image().mod_rows[..2], [0, 2]);
}

#[test]
fn what_init_declared_needs_a_note_on_for_a_latch_mask() {
    let mut v = Voices::new();
    let rng = [5 << 16; 8];
    assert_eq!(v.set_declared(0, rng, 1), dkrt_sdk::E_FORMAT);
    assert_eq!(v.set_declared(4 * 8, rng, 0), dkrt_sdk::E_FORMAT);
    assert_eq!(v.set_declared(0, rng, 0), dkrt_sdk::OK);
    assert_eq!(v.rows().image().row_rng[0], rng);
}

#[test]
fn the_ranges_of_a_machine_are_kept_by_its_key() {
    let mut v = Voices::new();
    v.set_ranges(7, [(1, 2); 8]);
    assert_eq!(v.ranges(7), Some([(1, 2); 8]));
    assert_eq!(v.ranges(8), None);
}
