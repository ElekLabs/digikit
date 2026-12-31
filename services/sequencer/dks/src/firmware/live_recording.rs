//! `FirmwareLiveRecording`: the firmware's own test of live recording (`cf.project.fn.live_rec` over `cf.window.fn.ui_states`, finding 147), UI task. On a host build there is no firmware: no project.
use dkrt_svc_rt::dkrt_abi::provider::Status;
use dkrt_svc_sequencer::LiveRecording;

pub struct FirmwareLiveRecording;

#[cfg(target_arch = "m68k")]
impl LiveRecording for FirmwareLiveRecording {
    fn on() -> Result<bool, Status> {
        extern "C" {
            fn seq_ui_states() -> u32;
            fn seq_live_recording(ui_states: u32) -> u32;
        }
        let absent = [seq_ui_states as usize, seq_live_recording as usize]
            .into_iter()
            .any(|f| core::hint::black_box(f) == 0);
        if absent {
            return Err(dkrt_sdk::E_NOT_FOUND);
        }
        // SAFETY: the port file resolves the symbols to the firmware's singleton getter and its predicate, which reads a byte of that object
        Ok(unsafe { seq_live_recording(seq_ui_states()) } & 0xff != 0)
    }
}

#[cfg(not(target_arch = "m68k"))]
impl LiveRecording for FirmwareLiveRecording {
    fn on() -> Result<bool, Status> {
        Err(dkrt_sdk::E_BUSY)
    }
}
