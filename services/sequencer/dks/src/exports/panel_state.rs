//! What the panel shows that a module asks about: live recording and the selected pattern. A handle `dk_sequencer_open` never gave out is `E_CONTRACT`.
use crate::firmware::live_recording::FirmwareLiveRecording;
use crate::firmware::selected_pattern::FirmwareSelectedPattern;
use crate::Owner as Sequencer;
use dkrt_sdk::{E_BUSY, E_CONTRACT};
use dkrt_svc_rt::dkrt_abi::provider::Status;

/// `call` of the owner for a module's handle, as the status of a C call.
fn answer(handle: *const u8, call: impl FnOnce(&Sequencer) -> Result<u32, Status>) -> i32 {
    if u8::try_from(handle as usize).map_or(true, |h| h == 0) {
        return E_CONTRACT;
    }
    crate::DK_SVC_OWNER
        .with(|s| match call(s) {
            Ok(value) => i32::try_from(value).unwrap_or(i32::MAX),
            Err(e) => e,
        })
        .unwrap_or(E_BUSY)
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_sequencer_live_recording(seq: *mut u8) -> i32 {
    answer(seq, |s| {
        s.live_recording::<FirmwareLiveRecording>().map(u32::from)
    })
}

#[cfg_attr(target_arch = "m68k", no_mangle)]
pub extern "C" fn dk_sequencer_selected_pattern(seq: *mut u8) -> i32 {
    answer(seq, |s| s.selected_pattern::<FirmwareSelectedPattern>())
}
