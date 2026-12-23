//! `DeviceTracks` and `DeviceTrigLook`: the `TracksFacet` and the `TrigLook` of the device this file is built for. The one place a cargo feature (`patchkit build` gives the device's) picks an impl; nothing else in the file branches on a device. No feature, or two, fails to compile.
#[cfg(feature = "dn2")]
pub use dkrt_svc_sequencer::{Dn2Tracks as DeviceTracks, Dn2TrigLook as DeviceTrigLook};
#[cfg(feature = "dt2")]
pub use dkrt_svc_sequencer::{Dt2Tracks as DeviceTracks, Dt2TrigLook as DeviceTrigLook};
#[cfg(feature = "st")]
pub use dkrt_svc_sequencer::{StTracks as DeviceTracks, StTrigLook as DeviceTrigLook};
