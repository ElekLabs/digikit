//! The `shortcuts` service as a service file: the `service!` call. The key routine (`key_routine.rs`) takes no
//! firmware site: the service takes a row of the shared table `key_subscribers` of `core/input` for it when it starts (`dkrt_svc_shortcuts::subscription`).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

mod gen_exports;
pub mod glue;
pub mod key_routine;

pub use key_routine::Owner;

dkrt_svc_rt::service!(
    Owner,
    "shortcuts",
    &[],
    parts = [Tick, Query, Command],
    hooks = [],
    fills = [],
    exports = gen_exports::exports(),
);
