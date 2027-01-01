//! `dk_shortcuts_mode_begin` and `dk_shortcuts_mode_end`.
use super::super::firmware::DK_MODE;
use crate::DK_SVC_OWNER;
use dkrt_svc_rt::ImportCore;
use dkrt_svc_shortcuts::module_calls::{begin_mode, end_mode, ModeKeyDecl};

/// `dk_shortcuts_mode_begin` (export of the file).
///
/// # Safety
/// As `begin_mode`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_mode_begin(keys: *const u8, count: u32, arg: *mut u8) -> i32 {
    // no owner: nothing would read the mode
    if !DK_SVC_OWNER.is_live() {
        return dkrt_sdk::E_BUSY;
    }
    begin_mode(
        &ImportCore,
        &DK_MODE,
        keys.cast::<ModeKeyDecl>(),
        count,
        arg,
    )
    .map_or_else(|status| status, |()| dkrt_sdk::OK)
}

/// `dk_shortcuts_mode_end` (export of the file).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_shortcuts_mode_end() {
    end_mode(&ImportCore, &DK_MODE);
}
