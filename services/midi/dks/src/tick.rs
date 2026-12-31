//! The file's own tick, once per UI pass: the actions that the MIDI task asked for. It is no part of the owner, so that the owner is free while a module's action
//! runs: the action may call the service (`dk_midi_*`).
use crate::firmware::MAPPINGS;
use dkrt_svc_rt::ImportCore;

/// # Safety
/// The UI task.
pub unsafe extern "C" fn actions(_: *mut u8) {
    dkrt_svc_midi::run_actions(&MAPPINGS, &ImportCore);
}
