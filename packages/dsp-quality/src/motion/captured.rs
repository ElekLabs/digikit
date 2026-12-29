//! A knob movement recorded outside the rig (the emulator or a device), judged with the measures of the rig. The recorder writes a
//! manifest beside the sound: which knob was moved how, where it was in each block and when a note started.

mod capture;
mod judge;

pub(crate) use judge::Captured;

#[cfg(test)]
mod tests;
