//! `FirmwarePasses`: the firmware's per-track pass counter as the service file reads it (`cf.sequencer.value.pass_counter`, a `u32` for each track).
//!
//! The extern is declared here (the value is `codegen = false`) and `[object.externs]` of `module.toml` names it: `patchkit pack` makes it the import `dk_fw_<hash>`, which the loader
//! resolves from the port file. The address is 0 when the port marks the name absent for the firmware; then every track reads pass 0. On a host build there is no firmware: pass 0.
use crate::device_tracks::DeviceTracks;
use dkrt_svc_sequencer::PassCounters;

/// The service's owner over the firmware's pass counters (`FirmwarePasses`).
pub type Owner = dkrt_svc_sequencer::Sequencer<FirmwarePasses, DeviceTracks>;

pub struct FirmwarePasses;

#[cfg(target_arch = "m68k")]
impl PassCounters for FirmwarePasses {
    fn pass(track: u32) -> u32 {
        use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
        use dkrt_svc_sequencer::TracksFacet;
        extern "C" {
            static seq_pass_counter: u32;
        }
        // SAFETY: only the address is taken, as the port file resolves it (the firmware's table of one word each track, 0 when absent); the read is a plain load.
        unsafe {
            let base = core::hint::black_box(
                DevAddr::of_static(core::ptr::addr_of!(seq_pass_counter)).get() as usize,
            );
            if base == 0 || track >= DeviceTracks::count() {
                0
            } else {
                core::ptr::read_volatile((base as *const u32).add(track as usize))
            }
        }
    }
}

#[cfg(not(target_arch = "m68k"))]
impl PassCounters for FirmwarePasses {
    fn pass(_track: u32) -> u32 {
        0
    }
}
