//! The file's own tick, once per UI pass: the actions that the MIDI task asked for. It is no part of the owner, so that the owner is free while a module's action
//! runs: the action may call the service (`dk_midi_*`).
use crate::firmware::MAPPINGS;
use dkrt_svc_rt::ImportCore;

#[cfg(target_arch = "m68k")]
extern "C" {
    fn dk_param_receive(p: dkrt_svc_rt::dkrt_abi::binding::TargetId, track: u32, value: i32) -> i32;
}

/// # Safety
/// The UI task.
pub unsafe extern "C" fn actions(_: *mut u8) {
    dkrt_svc_midi::run_actions(&MAPPINGS, &ImportCore);
    #[cfg(target_arch = "m68k")]
    dkrt_svc_midi::run_values(&MAPPINGS, |target, raw| {
        // SAFETY: the UI task; as a value from outside
        unsafe { dk_param_receive(target, 0, raw) };
    });
}
