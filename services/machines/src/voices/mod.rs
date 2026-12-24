//! What the DSP or the peer CPU plays.
pub mod dsp;
#[cfg(any(feature = "peer-audio", test))]
pub(crate) mod peer_voices;
pub mod voice_faults;
pub mod voice_ranges;
pub mod voice_rows;
