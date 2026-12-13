//! The `sequencer` service as a service file: the `service!` call and the one hook (`hooks.rs`), the entry of the audio-track trig builder through the core site relay, the pass counters (`passes.rs`), the pattern fields (`pattern.rs`), the tick that runs the pass clock (the `Tick` part of the owner), and the exports of `builder.rs` (`gen_exports.rs`).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]

pub mod builder;
#[rustfmt::skip]
mod gen_exports;
pub mod hooks;
pub mod passes;
pub mod pattern;

/// The service's owner over the firmware's pass counters (`passes::FirmwarePasses`).
pub type Owner = dkrt_svc_sequencer::Sequencer<passes::FirmwarePasses>;

dkrt_svc_rt::service!(
    Owner,
    "sequencer",
    &[],
    parts = [Tick],
    hooks = [(
        "cf.sequencer.hook.isr_build_trig_call",
        hooks::isr_build_trig_call
    )],
    fills = [],
    exports = gen_exports::exports()
);
