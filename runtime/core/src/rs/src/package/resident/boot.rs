//! The boot record the resident core keeps: what the package reports as it loads, takes down and reloads modules. The rows are in the modules' entries; the boot's own load loop
//! keeps its rows (`BootRows`) until the entries exist.
use super::table;
use dkrt_abi::module::LOG_NAME;
use dkrt_abi::resident::BootSummary;
use dkrt_sdk::{BOOT_ROWS, NEEDS_LEN};

/// `DKRT_BOOT`.
#[inline(always)]
pub(crate) fn info() -> &'static mut BootSummary {
    unsafe { &mut *table().views.boot_info }
}

/// Paths of the selection this boot loaded (for CAPACITY).
#[inline(always)]
pub(crate) fn selected() -> u32 {
    info().count
}

/// The `LOADS` reply body (version 2) into `out` (`dkrt_abi::state::loads_len(SEL_V1_PATHS)` bytes): the bytes written.
#[inline(always)]
pub(crate) unsafe fn loads(out: &mut [u8]) -> usize {
    debug_assert!(out.len() >= dkrt_abi::state::loads_len(dkrt_sdk::SEL_V1_PATHS));
    (table().boot.loads)(out.as_mut_ptr()) as usize
}

/// The `LOADS` reply body (version 3) from module `start` into `out`: the page of as many modules as fit, the bytes written.
#[inline(always)]
pub(crate) unsafe fn loads_page(start: usize, out: &mut [u8]) -> usize {
    (table().boot.loads_page)(start as u32, out.as_mut_ptr(), out.len() as u32) as usize
}

/// The index a live job loads the file at `path` into.
#[inline(always)]
pub(crate) unsafe fn live_index(path: *const u8, live: &[bool; BOOT_ROWS]) -> Result<usize, i32> {
    let mut at = 0u32;
    let r = (table().boot.live_index)(path, live.as_ptr(), &mut at);
    if r == 0 {
        Ok(at as usize)
    } else {
        Err(r)
    }
}

#[inline(always)]
pub(crate) unsafe fn begin_live(k: usize) {
    (table().boot.begin_live)(k as u32)
}

#[inline(always)]
pub(crate) unsafe fn report_module(
    k: usize,
    path: *const u8,
    res: i32,
    missing: &[u8; NEEDS_LEN],
    name: &[u8; LOG_NAME],
) {
    (table().boot.report_module)(k as u32, path, res, missing.as_ptr(), name.as_ptr())
}

#[inline(always)]
pub(crate) unsafe fn account_load(
    k: usize,
    path: *const u8,
    r: i32,
    missing: [u8; NEEDS_LEN],
    name: &[u8; LOG_NAME],
) {
    (table().boot.account_load)(k as u32, path, r, missing.as_ptr(), name.as_ptr())
}

#[inline(always)]
pub(crate) unsafe fn report_provider(path: &[u8], res: i32, hash: u32, base: u32) {
    (table().boot.report_provider)(path.as_ptr(), path.len() as u32, res, hash, base)
}

#[inline(always)]
pub(crate) unsafe fn report_dsp(idx: u32, r: i32) {
    (table().boot.report_dsp)(idx, r)
}

#[inline(always)]
pub(crate) unsafe fn report_taken_down(idx: u32, code: i32) {
    (table().boot.report_taken_down)(idx, code)
}
