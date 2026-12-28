//! `dk_shortcuts_check`.
use crate::DK_SVC_OWNER;
use dkrt_abi::binding::TargetId;
use dkrt_svc_rt::ImportCore;
use dkrt_svc_shortcuts::module_calls::CheckResult;

/// `dk_shortcuts_check` (export of the file).
///
/// # Safety
/// As `Shortcuts::check_into`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_check(
    module: u32,
    action: u32,
    hold: u32,
    press: u32,
    out: *mut u8,
) -> i32 {
    DK_SVC_OWNER
        .with(|s| {
            s.check_into(
                &ImportCore,
                TargetId::new(module, action),
                hold,
                press,
                out.cast::<CheckResult>(),
            )
        })
        .unwrap_or(Err(dkrt_sdk::E_BUSY))
        .map_or_else(|status| status, |()| dkrt_sdk::OK)
}
