//! `DeviceTracks`: the `TracksFacet` of the device this file is built for. The one place a cargo feature (`patchkit build` gives the device's) picks an impl; nothing else in the file branches on a device. No feature, or two, fails to compile.
#[cfg(feature = "dn2")]
pub use dkrt_svc_sequencer::Dn2Tracks as DeviceTracks;
#[cfg(feature = "dt2")]
pub use dkrt_svc_sequencer::Dt2Tracks as DeviceTracks;
#[cfg(feature = "st")]
pub use dkrt_svc_sequencer::StTracks as DeviceTracks;
