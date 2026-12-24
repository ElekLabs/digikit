//! What differs by the device this file is built for: its profile and the look of its trig keys. The one place a cargo feature (`patchkit build` gives the device's) picks a device; nothing else in the file branches on one. No feature, or two, fails to compile.
use dkrt_svc_sequencer::TrigLook;

#[cfg(feature = "dn2")]
pub use dkrt_svc_rt::dkrt_abi::profiles::DN2 as PROFILE;
#[cfg(feature = "dt2")]
pub use dkrt_svc_rt::dkrt_abi::profiles::DT2 as PROFILE;
#[cfg(feature = "st")]
pub use dkrt_svc_rt::dkrt_abi::profiles::ST as PROFILE;

// The trig keys' LED values: `plain` is what the stock step loop writes (finding 205 section 1), `rested` is our choice.
#[cfg(feature = "dn2")]
pub const TRIG_LOOK: TrigLook = TrigLook::new(0x11, 0x1a);
#[cfg(feature = "dt2")]
pub const TRIG_LOOK: TrigLook = TrigLook::new(0x11, 0x1a);
#[cfg(feature = "st")]
pub const TRIG_LOOK: TrigLook = TrigLook::new(3, 4);
