//! `dk_shortcuts_list` and `dk_shortcuts_revision`.
use crate::DK_SVC_OWNER;
use dkrt_svc_rt::ImportCore;
use dkrt_svc_shortcuts::module_calls::{on_ui_task, Entry};

/// `dk_shortcuts_list` (export of the file).
///
/// # Safety
/// As `Shortcuts::list_into`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_list(first: u32, out: *mut u8, max: u32) -> i32 {
    DK_SVC_OWNER
        .with(|s| s.list_into(&ImportCore, first, out.cast::<Entry>(), max))
        .unwrap_or(Err(dkrt_sdk::E_BUSY))
        .map_or_else(|status| status, |n| n as i32)
}

/// `dk_shortcuts_revision` (export of the file): 0 from another task.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_shortcuts_revision() -> u32 {
    if on_ui_task(&ImportCore).is_err() {
        return 0;
    }
    DK_SVC_OWNER.with(|s| s.revision()).unwrap_or(0)
}
