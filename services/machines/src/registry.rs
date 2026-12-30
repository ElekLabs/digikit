//! What more than one part reads of the machine and parameter rows: who leases a machine row (the table says), the code of the first run-time parameter row, the pool
//! sizes, the glyph table type and the texts of a machine row (`RegState`).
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

/// The glyph table of the machine parameters: a row of each (the codes are the rows').
pub type Glyphs = dkrt_svc_bitmap::glyph::GlyphTable<{ limits::PARAM_ROWS }>;

pub(crate) const KNOB_PARAM: u32 = 0x8000_0000;
pub(crate) const MAX_MACH: usize = crate::gen_resources::voice_rows::MAX;
pub(crate) const MAX_PARAM: usize = limits::PARAM_ROWS;
pub(crate) const MAX_PAGE: usize = crate::gen_resources::page_rows::MAX;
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
