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
        let v = crate::package::handlers::machines_fixture::vrows();
        v.row_owner[1] = dkrt_abi::dsp::PLACEHOLDER_OWNER;
        v.row_type[1] = 16;
        assert_eq!(check(), 0);
        v.row_owner[1] = 3; // a record that is not used
        assert_eq!(check(), 3);
        assert!(bad());
        *addr_of_mut!(DKRT_TABLE_BAD) = 0; // a failed check latches the flag for every later test
        crate::package::handlers::fx_fixture::reset_rows();
    }
}

/// The core runs the table checks of the loaded services with the mask of the used records (`Describe::table_check`): an effect row of a record that is not used, and a
/// `mod_fx` bit of such a record, are invariant 3 with the numbers the fx service reports; with no service file loaded the effect rows are not the core's to check.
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
        crate::package::handlers::fx_fixture::frows().fx_owner[1] = 3; // a record that is not used
        assert_eq!(
            check(),
            0,
            "without the fx service file nothing checks the effect rows"
        );
        let _fx = crate::package::handlers::fx_fixture::LoadedFx::new();
        assert_eq!(check(), 3);
        assert!(bad());
        reset();
        crate::package::handlers::fx_fixture::frows().mod_fx[2] = 1; // a row bit of a record that is not used
        assert_eq!(check(), 3);
        reset();
        assert_eq!(check(), 0);
    }
}
