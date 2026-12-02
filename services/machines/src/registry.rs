//! The registry state of the machines service (`DKRT_REG`: who owns each reserved machine, parameter and page row), its row counts and the texts of a machine row.
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_sdk::*;
use dkrt_svc_rows::rows_info::{w, RegState, MACH_TEXT};
use dkrt_svc_rows::RowTable;

/// The owner of machine row `k` (a module record + 1; 0: free, held as a MISSING placeholder, or `k` past the rows): what the machine-type table says (`RowTable::consumer`, one
/// byte, so any task may ask). The table is the one owner of who leases a row; the service keeps no copy.
pub fn mach_owner<C: CoreApi>(core: &C, types: &RowTable, k: usize) -> u8 {
    if k < MAX_MACH {
        types.consumer(core, types.first() + k as u32)
    } else {
        0
    }
}

/// The owners of all machine rows (`mach_owner` for each).
pub(crate) fn mach_owners<C: CoreApi>(core: &C, types: &RowTable) -> [u8; MAX_MACH] {
    types.consumers(core)
}

/// The code of the first run-time parameter row (a row `k` has code `param_first + k`); `u32::MAX` without a registry.
pub fn param_first<C: CoreApi>(core: &C) -> u32 {
    unsafe {
        let inf = dkrt_svc_rows::rows_info(core);
        if inf.is_null() {
            u32::MAX
        } else {
            iw(inf, w::P_DYN0)
        }
    }
}

/// The reserved machine, parameter and page rows as (rows the registry has, rows in use); (0, 0) without a registry (for CAPACITY).
pub(crate) unsafe fn counts<C: CoreApi>(core: &C, s: &RegState) -> [(u32, u32); 3] {
    let inf = dkrt_svc_rows::rows_info(core);
    if inf.is_null() {
        return [(0, 0); 3];
    }
    let used = |o: &[u8]| {
        let mut n = 0;
        let mut k = 0;
        while k < o.len() {
            if o[k] != 0 {
                n += 1;
            }
            k += 1;
        }
        n
    };
    [
        (iw(inf, w::M_DYN_N), used(&mach_owners(core, &s.types))),
        (iw(inf, w::P_DYN_N), s.params.used(core)),
        (iw(inf, w::PG_DYN_N), used(&s.page_owner)),
    ]
}

pub(crate) const KNOB_PARAM: u32 = 0x8000_0000;
pub(crate) const MAX_MACH: usize = limits::MACHINE_ROWS;
pub(crate) const MAX_PARAM: usize = limits::PARAM_ROWS;
pub(crate) const MAX_PAGE: usize = limits::PAGE_ROWS;
pub(crate) const KNOBS: usize = limits::PAGE_KNOBS;

/// The texts of machine row `k`: the long and short name copied into the row's own buffers (`MACH_TEXT` bytes each) and their firmware string representations
/// (upper-cased when `upper`). Returns the representations. One copy of the code for a module's rows and for the MISSING placeholder.
#[inline(never)]
pub(crate) unsafe fn machine_text(
    s: &mut RegState,
    k: usize,
    long: *const u8,
    short: *const u8,
    upper: bool,
) -> (u32, u32) {
    copy_text(s.s.mach_name[k].as_mut_ptr(), long, MACH_TEXT);
    copy_text(s.s.mach_short[k].as_mut_ptr(), short, MACH_TEXT);
    (
        dkrt_svc_rows::make_rep(
            s.s.rep_long[k].as_mut_ptr(),
            s.s.mach_name[k].as_ptr(),
            upper,
        ),
        dkrt_svc_rows::make_rep(
            s.s.rep_short[k].as_mut_ptr(),
            s.s.mach_short[k].as_ptr(),
            upper,
        ),
    )
}

pub(crate) unsafe fn copy_text(dst: *mut u8, src: *const u8, n: usize) {
    let mut i = 0;
    while i < n {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
}
