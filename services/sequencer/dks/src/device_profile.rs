//! The profile of the device this file is built for. The one place a cargo feature (`patchkit build` gives the device's) picks a device; nothing else in the file branches on one. No feature, or two, fails to compile.
#[cfg(feature = "dn2")]
pub use dkrt_svc_rt::dkrt_abi::profiles::DN2 as PROFILE;
#[cfg(feature = "dt2")]
pub use dkrt_svc_rt::dkrt_abi::profiles::DT2 as PROFILE;
#[cfg(feature = "st")]
pub use dkrt_svc_rt::dkrt_abi::profiles::ST as PROFILE;
