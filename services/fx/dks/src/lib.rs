//! The `fx` service as a service file (`services/fx.dks`): the `service!` call. The seven hooks of the effect pages are assembler in `hooks.rs`. A module declares its effects
//! in tables, so the file has no export of its own for a module.
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
// `global_asm!` on ColdFire is an experimental architecture of the compiler
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

use dkrt_sdk::records::KINDS_FX;
use dkrt_svc_fx::fx::Fx;

pub mod glyph;
#[rustfmt::skip]
mod gen_hooks;
mod hooks;
pub mod ui;
#[cfg(target_arch = "m68k")]
mod views;

dkrt_svc_rt::service!(
    Fx,
    "fx",
    &KINDS_FX,
    parts = [Records, Dsp, Tick, Describe, Reentry, ParameterStore],
    hooks = [..gen_hooks::hook_words],
    fills = [],
    patches = [("cf.page.hook.fx_param_set.knob", 4, glyph::knob_word)],
    exports = []
);
