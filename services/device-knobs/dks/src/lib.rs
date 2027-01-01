//! The `device-knobs` service as a service file: the `service!` call and the firmware.
// a host build has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

pub mod device;
pub mod exports;
pub mod firmware;
pub mod hooks;
mod gen_exports;
mod gen_hooks;

pub use firmware::{Fw, Owner};

dkrt_svc_rt::service!(
    Owner,
    "device-knobs",
    &[],
    parts = [DeviceKnobStore, State],
    hooks = [..gen_hooks::hook_words],
    fills = [],
    patches = [],
    exports = gen_exports::exports(),
);
