//! The `midi` service as a service file: the `service!` call, the statics the MIDI task shares with the UI task, and the leaves that take the firmware's handler words for a
//! control change and a note (`hooks.s`, the patches `cf.midi.hook.*_word`).
// a host build (the contract test) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

pub mod device;
pub mod exports;
pub mod firmware;
mod gen_exports;
pub mod hooks;
mod panel;
mod tick;

pub use firmware::{Fw, Owner};

dkrt_svc_rt::service!(
    Owner,
    "midi",
    &[],
    parts = [Tick],
    hooks = [],
    fills = [],
    patches = [
        ("cf.midi.hook.cc_word", 4, hooks::leaf),
        ("cf.midi.hook.note_on_word", 4, hooks::note_on_leaf),
        ("cf.midi.hook.note_off_word", 4, hooks::note_off_leaf)
    ],
    exports = gen_exports::exports(),
    tick = tick::actions
);
