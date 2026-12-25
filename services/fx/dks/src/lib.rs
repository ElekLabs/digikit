//! The `fx` service as a service file (`services/fx.dks`): the `service!` call and the exports. The eight hooks of the effect pages are assembler in `hooks.rs`; the builder calls of the
//! effects are the exports of `exports.rs` (they reach the owner), and `gen_exports.rs` (written by `patchkit gen`) lists them.
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
// `global_asm!` on ColdFire is an experimental architecture of the compiler
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

use dkrt_sdk::records::KINDS_FX;
use dkrt_svc_fx::fx::Fx;

#[rustfmt::skip]
mod gen_exports;
pub mod exports;
pub use exports as builder;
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
    parts = [Records, Dsp, Tick, Describe, Reentry],
    hooks = [..gen_hooks::hook_words],
    fills = [],
    patches = [("cf.page.hook.fx_param_set.knob", 4, glyph::knob_word)],
    exports = gen_exports::exports()
);
