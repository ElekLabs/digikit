//! The `device-knobs` service as a service file: the `service!` call and the firmware.
// a host build has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

pub mod device;
pub mod exports;
pub mod firmware;
mod gen_exports;

pub use firmware::{Fw, Owner};

dkrt_svc_rt::service!(
    Owner,
    "device-knobs",
    &[],
    parts = [DeviceKnobStore],
    hooks = [],
    fills = [],
    patches = [],
    exports = gen_exports::exports(),
);
