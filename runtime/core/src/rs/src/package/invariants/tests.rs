use super::*;
use crate::test_lock::LOCK;

/// The core's own rule of invariant 3: an unused record has no DSP range.
#[test]
fn a_record_that_is_not_used_has_no_dsp_range() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        *st() = core::mem::zeroed();
        *dsp::ds() = core::mem::zeroed();
        *dsp::col() = core::mem::zeroed();
        crate::package::handlers::fx_fixture::reset_rows();
        *addr_of_mut!(DKRT_TABLE_BAD) = 0;
        assert_eq!(check(), 0);
        crate::package::dsp::col().mod_len[2] = 64;
        assert_eq!(check(), 3);
        *addr_of_mut!(DKRT_TABLE_BAD) = 0; // a failed check latches the flag for every later test
        crate::package::dsp::col().mod_len[2] = 0;
    }
}

/// The module records of the index (invariant 5): a record in a slot must lie in the arena, hold its magic and name its slot.
#[test]
fn the_module_records_of_the_index_are_checked() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        *st() = core::mem::zeroed();
        *dsp::ds() = core::mem::zeroed();
        *dsp::col() = core::mem::zeroed();
        crate::package::handlers::fx_fixture::reset_rows();
        let latch = || *addr_of_mut!(DKRT_TABLE_BAD) = 0;
        latch();
        // a record in host memory is not in the arena
        let blk = crate::package::records::enroll_host_block(1, 16, None);
        assert_eq!(check(), 5);
        latch();
        // a record that names another slot
        crate::package::records::index().enroll(2, crate::package::records::index().raw(1));
        assert_eq!(check(), 5);
        latch();
        crate::package::records::index().release(2);
        crate::package::records::index().release(1);
        assert_eq!(check(), 0);
        latch();
        let _ = blk;
    }
}

/// A voice row that no module record owns because it is a MISSING placeholder (`PLACEHOLDER_OWNER`) is part of the consistent tables of the machines service; any
/// other owner of a record that is not used is invariant 3, with the numbers the machines service reports (the row and its owner).
#[test]
fn a_placeholder_voice_row_has_no_record_and_is_consistent_and_another_owner_of_a_free_record_is_not(
) {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        crate::package::provider_rows::test_machines();
        *st() = core::mem::zeroed();
        *dsp::ds() = core::mem::zeroed();
        *dsp::col() = core::mem::zeroed();
        crate::package::handlers::fx_fixture::reset_rows();
        *addr_of_mut!(DKRT_TABLE_BAD) = 0;
        use crate::package::handlers::machines_fixture::{claim_voice_rows, seed_placeholder};
        seed_placeholder(1, 16);
        assert_eq!(check(), 0);
        claim_voice_rows(2, 1, 0); // a record that is not used
        assert_eq!(check(), 3);
        assert!(bad());
        *addr_of_mut!(DKRT_TABLE_BAD) = 0; // a failed check latches the flag for every later test
        crate::package::handlers::fx_fixture::reset_rows();
    }
}

/// The core runs the table checks of the loaded services with the mask of the used records (`Describe::table_check`): an effect row held by a record that is not used is
/// invariant 3 with the numbers the fx service reports; with no service file loaded the effect rows are not the core's to check.
#[test]
fn the_core_runs_the_table_checks_of_the_services_and_logs_what_they_report() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    let reset = || unsafe {
        *st() = core::mem::zeroed();
        *dsp::ds() = core::mem::zeroed();
        *dsp::col() = core::mem::zeroed();
        crate::package::handlers::fx_fixture::reset_rows();
        *addr_of_mut!(DKRT_TABLE_BAD) = 0; // a failed check latches the flag for every later test
    };
    unsafe {
        reset();
        assert_eq!(
            check(),
            0,
            "without the fx service file nothing checks the effect rows"
        );
        let _fx = crate::package::handlers::fx_fixture::LoadedFx::new();
        crate::package::handlers::fx_fixture::claim_rows(2, 1); // a record that is not used
        assert_eq!(check(), 3);
        assert!(bad());
        reset();
        crate::package::handlers::fx_fixture::release_rows(2);
        assert_eq!(check(), 0);
    }
}

/// The arena's size has one owner, the resident core that claimed it (invariant 1 asks it): a used record at the top of the 2 MiB arena is inside, and the same record
/// against a resident whose arena is 512 KiB is outside. A package that holds the size it was compiled with answers the same to both. On a host no record passes
/// invariant 5 (the index holds host pointers), so 5 is the answer of a record that passed invariant 1.
#[test]
fn the_arena_bounds_are_the_ones_the_resident_says() {
    use crate::fake_platform::test_arena::TestArena;
    use core::mem::MaybeUninit;
    use dkrt_abi::resident::{check as accept, Group, Resident, ResidentTable, RESIDENT_MINOR};
    use std::boxed::Box;

    extern "C" fn half_a_mebibyte() -> u32 {
        512 * 1024 - 32
    }

    let _a = TestArena::lock();
    unsafe {
        *st() = core::mem::zeroed();
        *dsp::ds() = core::mem::zeroed();
        *dsp::col() = core::mem::zeroed();
        crate::package::handlers::fx_fixture::reset_rows();
        let latch = || *addr_of_mut!(DKRT_TABLE_BAD) = 0;
        latch();
        let row = crate::package::records::test_module(2);
        row.base = arena::base() + arena::size() - 64;
        row.size = 64;
        row.used = 1;
        assert_eq!(check(), 5);
        latch();

        let mut groups = MaybeUninit::<Resident>::uninit();
        assert!(accept(&crate::resident::TABLE, RESIDENT_MINOR, groups.as_mut_ptr()).is_ok());
        let mut fns = groups.assume_init().arena;
        fns.size = half_a_mebibyte;
        let mut smaller = core::ptr::read(&crate::resident::TABLE);
        smaller.arena = Box::leak(Box::new(Group::new(fns)));
        let smaller: &'static ResidentTable = Box::leak(Box::new(smaller));
        assert!(crate::package::resident::install(smaller).is_ok());
        let answer = check();
        assert!(crate::package::resident::install(&crate::resident::TABLE).is_ok());
        latch(); // a failed check latches the flag for every later test
        crate::package::records::index().release(2);
        assert_eq!(answer, 1);
    }
}
