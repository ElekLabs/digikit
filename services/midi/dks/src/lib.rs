//! The `midi` service as a service file: the `service!` call, the two statics the MIDI task shares with the UI task, and the leaf that takes the firmware's control change
//! handler word (`hooks.s`, patch `cf.midi.hook.cc_word`).
// a host build (the contract test) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

pub mod exports;
pub mod firmware;
mod gen_exports;
pub mod hooks;

pub use firmware::Fw;

pub type Owner = dkrt_svc_midi::Midi<Fw>;

dkrt_svc_rt::service!(
    Owner,
    "midi",
    &[],
    parts = [Tick],
    hooks = [],
    fills = [],
    patches = [("cf.midi.hook.cc_word", 4, hooks::leaf)],
    exports = gen_exports::exports(),
);
