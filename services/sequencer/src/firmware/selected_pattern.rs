//! `SelectedPattern`: the pattern the sequencer has selected, which the screen names (finding 213). During a queued switch it is not yet the one that plays.
//!
//! The service file implements the trait over the port's functions (`cf.pattern.fn.sequencer_states` and `selected_index`, `dks/src/firmware/selected_pattern.rs`).
use dkrt_abi::provider::Status;

pub trait SelectedPattern {
    /// The pattern, 0 (A01) to 127 (H16). `E_NOT_FOUND` when the device's port has no such function.
    fn index() -> Result<u32, Status>;
}
