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
use crate::package::dsp;
use crate::package::resident::state::st;
use crate::package::resident::{arena, dlog};
use core::ptr::{addr_of, addr_of_mut};
use dkrt_abi::mem::cstr_eq;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::REC_CEIL;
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
    // the resident claimed the arena: its bounds are asked, never compiled into the package
    let (arena_lo, arena_len) = (arena::base(), arena::size());
    let area = dsp::area_bytes();
    let mut i = 0;
    // 1. ranges inside the arena and the DSP area
    while i < REC_CEIL {
        let m = &crate::package::records::module(i);
        if m.used != 0 {
            if m.base < arena_lo
                || m.base - arena_lo > arena_len
                || m.size > arena_len - (m.base - arena_lo)
            {
                return fail(1, i, m.base, m.size);
            }
            if crate::package::dsp::col().mod_len[i] != 0
                && (crate::package::dsp::col().mod_off[i] > area
                    || crate::package::dsp::col().mod_len[i]
                        > area - crate::package::dsp::col().mod_off[i])
            {
                return fail(
                    1,
                    i,
                    crate::package::dsp::col().mod_off[i],
                    crate::package::dsp::col().mod_len[i],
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
                    if crate::package::dsp::col().mod_len[i] != 0
                        && crate::package::dsp::col().mod_len[j] != 0
                        && crate::package::dsp::col().mod_off[i]
                            < crate::package::dsp::col().mod_off[j]
                                + crate::package::dsp::col().mod_len[j]
                        && crate::package::dsp::col().mod_off[j]
                            < crate::package::dsp::col().mod_off[i]
                                + crate::package::dsp::col().mod_len[i]
                    {
                        return fail(
                            2,
                            i,
                            crate::package::dsp::col().mod_off[i],
                            crate::package::dsp::col().mod_off[j],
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
            && crate::package::dsp::col().mod_len[i] != 0
        {
            return fail(3, i, crate::package::dsp::col().mod_len[i], 0);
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
            // ast-grep-ignore: no-raw-device-address -- a pointer compared with the arena bounds: through DevAddr the package object moves by a few bytes
            let (lo, rec) = (at as usize as u32, &*at);
            if lo < arena_lo || lo - arena_lo >= arena_len {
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
mod tests;
