//! The live kit object the firmware points to.
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;

/// Is `a` in the cached DDR window of the device the runtime runs on? The window is a device fact: the profile of the device id (the generated table). A device
/// without a profile has no window.
fn in_ddr<C: CoreApi>(core: &C, a: u32) -> bool {
    dkrt_abi::platform::DeviceProfile::by_id(core.device_id()).is_some_and(|p| p.ddr_contains(a))
}

/// The live kit object (0 while the firmware has none); a pointer in a DDR cell, checked to lie in DDR. Any alignment: the Digitone II's kit objects are allocated at odd
/// addresses (its sound arrays have an odd stride), so the array's halfwords are read and written a byte at a time.
pub(crate) unsafe fn kit<C: CoreApi>(core: &C, inf: *const u32) -> u32 {
    let k = core.rd(iw(inf, w::KIT_PTR));
    if !in_ddr(core, k) {
        return 0;
    }
    k
}
