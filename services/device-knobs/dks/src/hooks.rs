//! The routines of the hooks where the firmware replaces a sound (`hooks.s`, the same code on every device) and what they call. The entries are declared in `gen_hooks.rs`.
use crate::Fw;
use dkrt_svc_device_knobs::{kit_restored, kit_written, sound_written};
use dkrt_svc_rt::dkrt_abi::core_api::CoreApi;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
use dkrt_svc_rt::dkrt_abi::parameter::TrackLimits;
use dkrt_svc_rt::ImportCore;

#[cfg(target_arch = "m68k")]
core::arch::global_asm!(include_str!("hooks.s"));

/// A Sound object was told that its record changed as a whole.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dkn_sound_written(sound: u32) {
    if let Some(limits) = TrackLimits::of(ImportCore.device_id()) {
        sound_written(&Fw::HOOKS, limits.sound_tracks, sound);
    }
}

/// The kit record at `record` got another kit.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dkn_kit_written(record: u32) {
    kit_written(&Fw::HOOKS, record);
}

/// The kit record at `record` gets the `len` bytes at `copy`.
///
/// # Safety
/// Both are `len` bytes of the firmware's memory.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dkn_kit_copied(record: u32, copy: u32, len: u32) {
    let Some(limits) = TrackLimits::of(ImportCore.device_id()) else {
        return;
    };
    // SAFETY: the caller's
    let (now, copy) = unsafe {
        (
            core::slice::from_raw_parts(DevAddr::new(record).ptr::<u8>(), len as usize),
            core::slice::from_raw_parts(DevAddr::new(copy).ptr::<u8>(), len as usize),
        )
    };
    kit_restored(&Fw::HOOKS, limits.sound_tracks, record, now, copy);
}
