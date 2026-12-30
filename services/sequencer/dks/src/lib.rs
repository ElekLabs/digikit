//! The `sequencer` service as a service file: the profile of the device it is built for (`device_profile.rs`), the `service!` call and its two relay hooks (`hooks.rs`; the list is `gen_hooks.rs`, written from module.toml): the entry of the audio-track trig builder, and the grid's trig-key LED write, the firmware seams (`firmware/`: pass counters, pattern fields and the rest), the tick that runs the pass clock (the `Tick` part of the owner), and the exports of `exports.rs` (`gen_exports.rs`).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

pub mod device_profile;
pub mod exports;
pub mod firmware;
#[rustfmt::skip]
mod gen_exports;
#[rustfmt::skip]
mod gen_hooks;
pub mod hooks;
pub mod trig_state;

pub use firmware::passes::Owner;

dkrt_svc_rt::service!(
    Owner,
    "sequencer",
    &[],
    parts = [Tick],
    hooks = [..gen_hooks::hook_words],
    fills = [],
    exports = gen_exports::exports()
);
