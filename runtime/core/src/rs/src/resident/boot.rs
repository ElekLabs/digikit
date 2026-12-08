//! `BootFns`: the boot record events. `report_dsp` and `report_taken_down` are the owner's own `extern "C"` functions.
use crate::boot;
use dkrt_abi::module::LOG_NAME;
use dkrt_abi::resident::{BootFns, Group};
use dkrt_sdk::{BOOT_ROWS, NEEDS_LEN, SEL_V1_PATHS};

unsafe extern "C" fn report_module(k: u32, path: *const u8, result: i32, missing: *const u8, name: *const u8) {
    boot::report_module(k as usize, path, result, &*(missing as *const [u8; NEEDS_LEN]), &*(name as *const [u8; LOG_NAME]))
}
unsafe extern "C" fn report_provider(path: *const u8, len: u32, result: i32, hash: u32, base: u32) {
    boot::report_provider(core::slice::from_raw_parts(path, len as usize), result, hash, base)
}
unsafe extern "C" fn begin_live(k: u32) {
    boot::begin_live(k as usize)
}
unsafe extern "C" fn live_index(path: *const u8, live: *const bool, out: *mut u32) -> i32 {
    match boot::live_index(path, &*(live as *const [bool; BOOT_ROWS])) {
        Ok(i) => {
            *out = i as u32;
            0
        }
        Err(e) => e,
    }
}
unsafe extern "C" fn account_load(k: u32, path: *const u8, result: i32, missing: *const u8, name: *const u8) {
    boot::account_load(k as usize, path, result, *(missing as *const [u8; NEEDS_LEN]), &*(name as *const [u8; LOG_NAME]))
}
unsafe extern "C" fn loads(out: *mut u8) -> u32 {
    boot::loads_reply(core::slice::from_raw_parts_mut(out, dkrt_abi::state::loads_len(SEL_V1_PATHS))) as u32
}
unsafe extern "C" fn loads_page(start: u32, out: *mut u8, room: u32) -> u32 {
    boot::loads_page(start as usize, core::slice::from_raw_parts_mut(out, room as usize)) as u32
}

pub(super) static FNS: Group<BootFns> = Group::new(BootFns {
    report_module,
    report_provider,
    report_dsp: boot::report_dsp,
    report_taken_down: boot::report_taken_down,
    begin_live,
    live_index,
    account_load,
    loads,
    loads_page,
});
