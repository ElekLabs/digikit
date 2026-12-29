//! A knob movement recorded outside the rig (the emulator or a device), judged with the measures of the rig. The recorder writes a
//! manifest beside the sound: which knob was moved how, where it was in each block and when a note started.

mod capture;
mod judge;
mod limit;
mod notes;
mod proof;

pub(crate) use judge::Captured;
pub(crate) use limit::{Noise, excluded, worst};

#[cfg(test)]
mod tests;
