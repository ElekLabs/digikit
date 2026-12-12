//! The `shortcuts` service as a service file: the `service!` call and the exports (`gen_exports.rs`, the builder calls `dk_shortcuts_open` and `dk_shortcuts_bind` in `builder.rs`). The key routine (`key_routine.rs`) takes no
//! firmware site: the service takes a row of the shared table `key_subscribers` of `core/input` for it when it starts (`dkrt_svc_shortcuts::subscription`).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

use dkrt_sdk::records::KINDS_SHORTCUTS;

pub mod builder;
#[rustfmt::skip]
mod gen_exports;
pub mod key_routine;

pub use key_routine::Owner;

dkrt_svc_rt::service!(
    Owner,
    "shortcuts",
    &KINDS_SHORTCUTS,
    parts = [Records, Tick, Query],
    hooks = [],
    fills = [],
    exports = gen_exports::exports()
);
