//! Each verb of `Voices` on a fresh object, over a core with four voice rows.
use super::*;
use crate::type_numbers::{State, TypeNumbers};
use dkrt_abi::dsp::{
    DspSec, Job, FREE_TYPE, L2_BYTE_BASE, PLACEHOLDER_OWNER, VOICE_ENTRY, VOICE_TYPE, VOICE_V3,
};
use dkrt_abi::service::Claim;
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
    assert_eq!(v.set_declared(0, rng, 1, 0), dkrt_sdk::E_FORMAT);
    assert_eq!(v.set_declared(4 * 8, rng, 0, 0), dkrt_sdk::E_FORMAT);
    assert_eq!(v.set_declared(0, rng, 0, 0), dkrt_sdk::OK);
    assert_eq!(v.rows().image().row_rng[0], rng);
}

#[test]
fn the_ranges_of_a_machine_are_kept_by_its_key() {
    let mut v = Voices::new();
    v.set_ranges(7, [(1, 2); 8]);
    assert_eq!(v.ranges(7), Some([(1, 2); 8]));
    assert_eq!(v.ranges(8), None);
}

/// A map that holds no number.
fn no_numbers() -> TypeNumbers {
    TypeNumbers::new(std::boxed::Box::leak(std::boxed::Box::new(State::new())))
}

/// The voice table of a DSP section for the pinned types `types`, each with entry address `entry`.
fn table(types: &[u32], entry: u32) -> std::vec::Vec<u8> {
    let mut s = std::vec![0u8; VOICE_V3 as usize * types.len()];
    for (i, t) in types.iter().enumerate() {
        let mut put = |at: u32, v: u32| {
            s[VOICE_V3 as usize * i + at as usize..][..4].copy_from_slice(&v.to_be_bytes())
        };
        put(VOICE_TYPE, *t);
        put(VOICE_ENTRY, entry);
    }
    s
}

fn job(s: &[u8]) -> Job {
    let mut job = Job::empty();
    job.voices = s.as_ptr();
    job.vstride = VOICE_V3;
    job.nvoice = s.len() as u32 / VOICE_V3;
    job
}

fn section(s: &[u8]) -> DspSec {
    DspSec {
        s: s.as_ptr(),
        version: 3,
        size: s.len() as u32,
        image_size: 0x1000,
        image_off: 0,
        reloc_off: 0,
        nreloc: 0,
        import_off: 0,
        nimport: 0,
        voice_off: 0,
        nvoice: s.len() as u32 / VOICE_V3,
        fx_off: 0,
        nfx: 0,
        vstride: VOICE_V3,
        bank_off: 0,
    }
}

/// Module record 0 claims rows for `types`, and the DSP holds them.
fn loaded(v: &mut Voices, core: &FakeCore, types: &[u32]) {
    let s = table(types, 0x40);
    let job = job(&s);
    let mut c = Claim {
        rec: 0,
        job: &job,
        base: L2_BYTE_BASE,
        byte_shift: 0,
        state_at: 0,
    };
    // SAFETY: the voice entries lie in `s`, which outlives the call
    unsafe { v.claim(core, &RowTable::CLOSED, &no_numbers(), &mut c) };
    for k in 0..types.len() {
        *v.rows.publish_mark(k) = 1;
    }
}

#[test]
fn clear_frees_a_published_row_parks_it_in_a_reload_and_keeps_it_when_the_dsp_refuses() {
    let (core, mut v) = (core(), Voices::new());
    let numbers = no_numbers();
    // SAFETY (here and below): the core gives the image's table
    let clear = |v: &mut Voices| unsafe { v.clear(&core, &RowTable::CLOSED, &numbers, 0) };
    loaded(&mut v, &core, &[16]);
    core.link.borrow_mut().t.script.push_back(Some(92));
    assert!(!clear(&mut v));
    assert_eq!((rows(&v)[0], v.rows.published(0)), ((1, 16), 1));
    assert!(clear(&mut v));
    // freed for the DSP, the module's until its release
    assert_eq!((rows(&v)[0], v.rows.published(0)), ((1, 16), 0));
    // SAFETY: the core gives the image's table
    unsafe { v.release(&core, &RowTable::CLOSED, 0) };
    loaded(&mut v, &core, &[17]);
    core.live_op.set(1);
    assert!(clear(&mut v));
    assert_eq!(rows(&v)[0], parked(17));
    assert_eq!(v.rows.mod_rows(0) & 1, 0);
}

#[test]
fn make_room_frees_only_the_placeholders_the_job_needs_and_none_of_its_types() {
    let (core, mut v) = (core(), Voices::new());
    let numbers = no_numbers();
    let mut gave = std::vec::Vec::new();
    let mut room = |v: &mut Voices, types: &[u32]| {
        let s = table(types, 0x40);
        // SAFETY: the voice entries lie in `s`; the core gives the image's table
        let r = unsafe { v.make_room(&core, &numbers, &job(&s), &mut |t| gave.push(t)) };
        (r, core::mem::take(&mut gave))
    };
    for t in 16..20 {
        // SAFETY: the core gives the image's table
        assert_eq!(unsafe { v.park_missing(&core, t) }, Some(true));
    }
    assert_eq!(room(&mut v, &[16]), (dkrt_sdk::OK, std::vec![]));
    core.link.borrow_mut().t.script.push_back(Some(92));
    assert_eq!(room(&mut v, &[20]), (dkrt_sdk::E_BUSY, std::vec![]));
    assert_eq!(rows(&v), [16, 17, 18, 19].map(parked));
    assert_eq!(room(&mut v, &[19, 20]), (dkrt_sdk::OK, std::vec![18]));
    assert_eq!(
        rows(&v),
        [parked(16), parked(17), FREE, parked(19)],
        "one row for one voice without a placeholder"
    );
}

#[test]
fn check_rows_counts_free_rows_placeholders_and_the_rows_of_the_module_in_reload() {
    let (core, mut v) = (core(), Voices::new());
    let numbers = no_numbers();
    let check = |v: &Voices, types: &[u32]| {
        let s = table(types, 0x40);
        // SAFETY: the voice table lies in `s`; the core gives the image's table
        unsafe { v.check_rows(&core, &numbers, &section(&s)) }
    };
    let four = [16, 17, 18, 19];
    assert_eq!(check(&v, &four), dkrt_sdk::OK);
    assert_eq!(check(&v, &[16, 17, 18, 19, 20]), dkrt_sdk::E_DSP_ROWS);
    loaded(&mut v, &core, &[16]);
    // SAFETY: as above
    assert_eq!(unsafe { v.park_missing(&core, 17) }, Some(true));
    assert_eq!(check(&v, &[18, 19, 20]), dkrt_sdk::OK);
    assert_eq!(check(&v, &four), dkrt_sdk::E_DSP_ROWS);
    core.live_op.set(1);
    assert_eq!(check(&v, &four), dkrt_sdk::OK);
}

#[test]
fn check_types_refuses_a_type_out_of_range_in_use_or_twice_and_a_bad_entry() {
    let (core, mut v) = (core(), Voices::new());
    let numbers = no_numbers();
    let check = |v: &Voices, types: &[u32], entry: u32| {
        let s = table(types, entry);
        // SAFETY: the voice table lies in `s`; the core gives the image's table
        unsafe { v.check_types(&core, &numbers, &section(&s)) }
    };
    assert_eq!(check(&v, &[16, 17], 0x40), dkrt_sdk::OK);
    for (types, entry) in [
        (&[5][..], 0x40),
        (&[16, 16][..], 0x40),
        (&[16][..], 0x41),
        (&[16][..], 0x1000),
    ] {
        assert_eq!(
            check(&v, types, entry),
            dkrt_sdk::E_DSP_TYPE,
            "{types:?} {entry:#x}"
        );
    }
    loaded(&mut v, &core, &[16]);
    // SAFETY: as above
    assert_eq!(unsafe { v.park_missing(&core, 17) }, Some(true));
    assert_eq!(check(&v, &[16], 0x40), dkrt_sdk::E_DSP_TYPE);
    assert_eq!(check(&v, &[17], 0x40), dkrt_sdk::OK);
    core.live_op.set(1);
    assert_eq!(check(&v, &[16], 0x40), dkrt_sdk::OK);
}
