//! The consistency check of the runtime's tables (docs/design/module-sdk.md 6.1): one table of module records, with the ColdFire
//! arena ranges and the DSP area ranges tied to the record that owns them, and the tables of the services (voice rows, effect rows) checked against the used records.
//!
//! `check` runs at the end of every load attempt and every unload (`loader`). It reads the tables and changes nothing but `TABLE_BAD`
//! and one log event. Once a check has failed, the loader refuses every new load with `E_TABLE`.
//!
//! The invariants (the number is what `check` returns and the `TABLE_BAD` event carries):
//! 1. a used record's ColdFire range lies inside the arena, and its DSP range (when it has one) inside the DSP area;
//! 2. the ColdFire ranges of used records are pairwise disjoint, and so are their DSP ranges;
//! 3. an unused record has no DSP range; the tables of every service agree with the record table (`Describe::table_check`: the voice rows and the effect rows each
//!    follow one rule: every owned row belongs to a used record whose row mask has the row's bit, and every bit of a used record's mask is a row it owns; an unused
//!    record has no rows).
//! 4. no two used records have the same name;
//! 5. a used module record has its `ModuleRecord` at the tail of the module's block, and every enrolled record lies in the arena, holds its magic, names its own slot and its block.
use crate::package::dsp_host;
use crate::package::resident::state::st;
use crate::package::resident::{arena, dlog};
use core::ptr::{addr_of, addr_of_mut};
use dkrt_abi::mem::cstr_eq;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::REC_CEIL;
use dkrt_sdk::ARENA_BYTES;
use dkrt_sdk::*;

/// 1 once a check has failed: the loader then refuses every load. Named so a host can peek it (`DKRT_TABLE_BAD` in plan.json symbols).
#[no_mangle]
pub static mut DKRT_TABLE_BAD: u8 = 0;

pub fn bad() -> bool {
    unsafe { *addr_of!(DKRT_TABLE_BAD) != 0 }
}

unsafe fn fail(inv: u32, module: usize, a: u32, b: u32) -> u32 {
    *addr_of_mut!(DKRT_TABLE_BAD) = 1;
    dlog::ev(
        logk::TABLE_BAD,
        logk::F_ERROR,
        [inv, module as u32, a, b, 0],
    );
    inv
}

/// 0 when every invariant holds, else the number of the first one that does not (and one `TABLE_BAD` event).
pub unsafe fn check() -> u32 {
    let arena_lo = arena::base();
    let area = dsp_host::area_bytes();
    let mut i = 0;
    // 1. ranges inside the arena and the DSP area
    while i < REC_CEIL {
        let m = &crate::package::records::module(i);
        if m.used != 0 {
            if m.base < arena_lo
                || m.base - arena_lo > ARENA_BYTES as u32
                || m.size > ARENA_BYTES as u32 - (m.base - arena_lo)
            {
                return fail(1, i, m.base, m.size);
            }
            if crate::package::dsp_host::col().mod_len[i] != 0
                && (crate::package::dsp_host::col().mod_off[i] > area
                    || crate::package::dsp_host::col().mod_len[i]
                        > area - crate::package::dsp_host::col().mod_off[i])
            {
                return fail(
                    1,
                    i,
                    crate::package::dsp_host::col().mod_off[i],
                    crate::package::dsp_host::col().mod_len[i],
                );
            }
        }
        i += 1;
    }
    // 2. pairwise disjoint (both ranges are inside their areas now: no overflow)
    i = 0;
    while i < REC_CEIL {
        if crate::package::records::module(i).used != 0 {
            let mut j = i + 1;
            while j < REC_CEIL {
                if crate::package::records::module(j).used != 0 {
                    let (a, b) = (
                        &crate::package::records::module(i),
                        &crate::package::records::module(j),
                    );
                    if a.base < b.base + b.size && b.base < a.base + a.size {
                        return fail(2, i, a.base, b.base);
                    }
                    if crate::package::dsp_host::col().mod_len[i] != 0
                        && crate::package::dsp_host::col().mod_len[j] != 0
                        && crate::package::dsp_host::col().mod_off[i]
                            < crate::package::dsp_host::col().mod_off[j]
                                + crate::package::dsp_host::col().mod_len[j]
                        && crate::package::dsp_host::col().mod_off[j]
                            < crate::package::dsp_host::col().mod_off[i]
                                + crate::package::dsp_host::col().mod_len[i]
                    {
                        return fail(
                            2,
                            i,
                            crate::package::dsp_host::col().mod_off[i],
                            crate::package::dsp_host::col().mod_off[j],
                        );
                    }
                }
                j += 1;
            }
        }
        i += 1;
    }
    // 3. an unused record has no DSP range; the tables of the services agree with the used records (below)
    i = 0;
    while i < REC_CEIL {
        if crate::package::records::module(i).used == 0
            && crate::package::dsp_host::col().mod_len[i] != 0
        {
            return fail(3, i, crate::package::dsp_host::col().mod_len[i], 0);
        }
        i += 1;
    }
    // the tables of the services (voice rows, effect rows) against the used records
    let mut used = RecordMask::EMPTY;
    i = 0;
    while i < REC_CEIL {
        if crate::package::records::module(i).used != 0 {
            used.insert(i);
        }
        i += 1;
    }
    let mut fault = dkrt_abi::service::TableFault::default();
    if crate::package::handlers::services().table_check(&used, &mut fault) != 0 {
        return fail(3, fault.module as usize, fault.a, fault.b);
    }
    // 4. names are unique
    i = 0;
    while i < REC_CEIL {
        if crate::package::records::module(i).used != 0 {
            let mut j = i + 1;
            while j < REC_CEIL {
                if crate::package::records::module(j).used != 0
                    && cstr_eq(
                        crate::package::records::module(i).name.as_ptr(),
                        crate::package::records::module(j).name.as_ptr(),
                    )
                {
                    return fail(4, i, j as u32, 0);
                }
                j += 1;
            }
        }
        i += 1;
    }
    // 5. the module records of the index
    i = 0;
    while i < REC_CEIL {
        let at = crate::package::records::index().raw(i);
        let m = &crate::package::records::module(i);
        if at.is_null() {
            if m.used != 0 {
                return fail(5, i, m.base, 0);
            }
        } else {
            let (lo, rec) = (at as usize as u32, &*at);
            if lo < arena_lo || lo - arena_lo >= ARENA_BYTES as u32 {
                return fail(5, i, lo, 1);
            }
            if !rec.is_live() || rec.rec() != i {
                return fail(5, i, rec.rec() as u32, 2);
            }
            if m.used != 0 && rec.block() != m.base {
                return fail(5, i, rec.block(), m.base);
            }
        }
        i += 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_lock::LOCK;

    /// The core's own rule of invariant 3: an unused record has no DSP range.
    #[test]
    fn a_record_that_is_not_used_has_no_dsp_range() {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            *st() = core::mem::zeroed();
            *dsp_host::ds() = core::mem::zeroed();
            *dsp_host::col() = core::mem::zeroed();
            crate::package::handlers::fx_fixture::reset_rows();
            *addr_of_mut!(DKRT_TABLE_BAD) = 0;
            assert_eq!(check(), 0);
            crate::package::dsp_host::col().mod_len[2] = 64;
            assert_eq!(check(), 3);
            *addr_of_mut!(DKRT_TABLE_BAD) = 0; // a failed check latches the flag for every later test
            crate::package::dsp_host::col().mod_len[2] = 0;
        }
    }

    /// The module records of the index (invariant 5): a record in a slot must lie in the arena, hold its magic and name its slot.
    #[test]
    fn the_module_records_of_the_index_are_checked() {
        let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
        unsafe {
            *st() = core::mem::zeroed();
            *dsp_host::ds() = core::mem::zeroed();
            *dsp_host::col() = core::mem::zeroed();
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
            *dsp_host::ds() = core::mem::zeroed();
            *dsp_host::col() = core::mem::zeroed();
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
            *dsp_host::ds() = core::mem::zeroed();
            *dsp_host::col() = core::mem::zeroed();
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
}
