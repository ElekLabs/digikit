//! `LiveRecording`: whether the firmware records what the hands do now: the transport plays and live recording is on (finding 147). A knob turned then locks its step.
//!
//! The service file implements the trait over the port's function (`cf.project.fn.live_rec`, `dks/src/firmware/live_recording.rs`).
use dkrt_abi::provider::Status;

pub trait LiveRecording {
    /// Whether live recording is on now. `E_NOT_FOUND` when the device's port has no such function.
    fn on() -> Result<bool, Status>;
}
