//! The `sequencer` service as a service file: the facet of the device it is built for (`device_tracks.rs`), the `service!` call and its two relay hooks (`hooks.rs`): the entry of the audio-track trig builder, and the grid's trig-key LED write, the pass counters (`passes.rs`), the pattern fields (`pattern.rs`), the tick that runs the pass clock (the `Tick` part of the owner), and the exports of `builder.rs` (`gen_exports.rs`).
#![deny(clippy::fn_to_numeric_cast_any)]
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

pub mod builder;
pub mod device_tracks;
#[rustfmt::skip]
mod gen_exports;
pub mod hooks;
pub mod passes;
pub mod pattern;
pub mod steps;
pub mod transport;
pub mod view_page;

pub use passes::Owner;

dkrt_svc_rt::service!(
    Owner,
    "sequencer",
    &[],
    parts = [Tick],
    hooks = [
        (
            "cf.sequencer.hook.isr_build_trig_call",
            hooks::isr_build_trig_call
        ),
        ("cf.sequencer.hook.grid_trig_led", hooks::grid_trig_led)
    ],
    fills = [],
    exports = gen_exports::exports()
);
