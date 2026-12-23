//! `FirmwareSteps`: the firmware's per-track current step as the service file reads it (`cf.sequencer.value.current_step`, a byte for each track).
//!
//! The extern is declared here (the value is `codegen = false`) and `[object.externs]` of `module.toml` names it: `patchkit pack` makes it the import `dk_fw_<hash>`, which the loader resolves from
//! the port file. The address is 0 when the port marks the name absent for the firmware: the read is `E_NOT_FOUND`, never a step 0. A host build has no firmware: the same.
use dkrt_sdk::E_NOT_FOUND;
#[cfg(target_arch = "m68k")]
use dkrt_sdk::E_RANGE;
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_sequencer::CurrentSteps;

pub struct FirmwareSteps;

#[cfg(target_arch = "m68k")]
impl CurrentSteps for FirmwareSteps {
    fn step(track: u32) -> Result<u32, Status> {
        use crate::device_tracks::DeviceTracks;
        use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;
        use dkrt_svc_sequencer::TracksFacet;
        extern "C" {
            static seq_current_step: u8;
        }
        // SAFETY: only the address is taken, as the port file resolves it (the firmware's table of one byte each track, 0 when absent); the read is a plain load
        unsafe {
            let base = core::hint::black_box(
                DevAddr::of_static(core::ptr::addr_of!(seq_current_step)).get() as usize,
            );
            if base == 0 {
                Err(E_NOT_FOUND)
            } else if track >= DeviceTracks::count() {
                Err(E_RANGE)
            } else {
                Ok(u32::from(core::ptr::read_volatile(
                    (base as *const u8).add(track as usize),
                )))
            }
        }
    }
}

#[cfg(not(target_arch = "m68k"))]
impl CurrentSteps for FirmwareSteps {
    fn step(_track: u32) -> Result<u32, Status> {
        Err(E_NOT_FOUND)
    }
}
