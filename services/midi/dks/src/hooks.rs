//! The control change as the MIDI task brings it: the leaf of `hooks.s` and the function it calls.
use crate::firmware::{Fw, CALLS, MAPPINGS};
use crate::Owner;
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_rt::dkrt_abi::parameter::TrackLimits;
use dkrt_svc_rt::ImportCore;

#[cfg(target_arch = "m68k")]
core::arch::global_asm!(include_str!("hooks.s"));

#[cfg(target_arch = "m68k")]
extern "C" {
    fn midi_cc_leaf();
}
#[cfg(not(target_arch = "m68k"))]
extern "C" fn midi_cc_leaf() {}

/// The bytes of the patch: the address of the leaf.
pub fn leaf(_: &Owner) -> u32 {
    DevAddr::of_code(midi_cc_leaf as *const ()).get()
}

/// One control change in the MIDI task: not 0 when a mapping set a knob.
///
/// # Safety
/// `message` points at the three bytes of the message.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn midi_cc_take(message: *const [u8; 3]) -> u32 {
    let Some(limits) = TrackLimits::of(ImportCore.device_id()) else {
        return 0;
    };
    // SAFETY: the dispatch gives the message
    u32::from(CALLS.run(&MAPPINGS, unsafe { *message }, &Fw, limits))
}
