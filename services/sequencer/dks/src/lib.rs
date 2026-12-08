//! The `sequencer` service as a service file: the `service!` call and the one hook (`hooks.rs`), the entry of the audio-track trig builder through the core site relay, and the exports `dk_sequencer_open` and `dk_sequencer_skip_tracks` (`builder.rs`, `gen_exports.rs`).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

pub mod builder;
#[rustfmt::skip]
mod gen_exports;
pub mod hooks;

pub use dkrt_svc_sequencer::Sequencer as Owner;

dkrt_svc_rt::service!(
    Owner,
    "sequencer",
    &[],
    parts = [],
    hooks = [(
        "cf.sequencer.hook.isr_build_trig_call",
        hooks::isr_build_trig_call
    )],
    fills = [],
    exports = gen_exports::exports()
);
