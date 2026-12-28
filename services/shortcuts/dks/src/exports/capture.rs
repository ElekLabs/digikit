//! `dk_shortcuts_capture`, `dk_shortcuts_capture_result` and `dk_shortcuts_capture_cancel`.
use crate::DK_SVC_OWNER;
use dkrt_abi::binding::TargetId;
use dkrt_svc_rt::ImportCore;
use dkrt_svc_shortcuts::module_calls::CaptureResult;

/// `dk_shortcuts_capture` (export of the file).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_shortcuts_capture(module: u32, action: u32) -> i32 {
    DK_SVC_OWNER
        .with(|s| s.capture_by_module(&ImportCore, TargetId::new(module, action)))
        .unwrap_or(Err(dkrt_sdk::E_BUSY))
        .map_or_else(|status| status, |()| dkrt_sdk::OK)
}

/// `dk_shortcuts_capture_result` (export of the file).
///
/// # Safety
/// As `Shortcuts::capture_into`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_capture_result(out: *mut u8) -> i32 {
    DK_SVC_OWNER
        .with(|s| s.capture_into(&ImportCore, out.cast::<CaptureResult>()))
        .unwrap_or(Err(dkrt_sdk::E_BUSY))
        .map_or_else(|status| status, |()| dkrt_sdk::OK)
}

/// `dk_shortcuts_capture_cancel` (export of the file).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_shortcuts_capture_cancel() {
    DK_SVC_OWNER.with(|s| s.cancel_by_module(&ImportCore));
}
