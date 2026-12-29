//! `FirmwareTransport`: the firmware's own transport test as the service file calls it (`cf.project.fn.transport_state`, `u32 ()`): both play words ORed, 0 stopped, 1 playing, 2 paused (finding 147).
//!
//! The extern is `seq_transport_state` (`[object.externs]` of `module.toml`): `patchkit pack` makes it the import `dk_fw_<hash>`, which the loader resolves from the port file. The call is a plain
//! read of two words and runs in the UI task. On a host build there is no firmware: the transport is never stopped, so the keys follow the counter.
use dkrt_svc_sequencer::Transport;

pub struct FirmwareTransport;

#[cfg(target_arch = "m68k")]
impl Transport for FirmwareTransport {
    fn stopped() -> bool {
        extern "C" {
            fn seq_transport_state() -> u32;
        }
        // SAFETY: the port file resolves the symbol to the firmware's predicate, which takes no argument and reads two words
        unsafe { seq_transport_state() == 0 }
    }
}

#[cfg(not(target_arch = "m68k"))]
impl Transport for FirmwareTransport {
    fn stopped() -> bool {
        false
    }
}
