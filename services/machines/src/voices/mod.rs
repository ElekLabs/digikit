//! What the DSP or the peer CPU plays.
pub mod declared;
pub mod dsp;
pub mod guard;
#[cfg(any(feature = "peer-audio", test))]
pub(crate) mod peer_voices;
pub mod rows;
