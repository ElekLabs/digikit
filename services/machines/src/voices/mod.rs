//! What the DSP or the peer CPU plays.
pub mod dsp;
#[cfg(any(feature = "peer-audio", test))]
pub(crate) mod peer_voices;
pub mod voice_faults;
pub mod voice_ranges;
pub mod voice_rows;
// the file is named after the noun it owns, like every owner's
#[allow(clippy::module_inception)]
mod voices;

pub use voices::Voices;
