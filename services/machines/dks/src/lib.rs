//! The `machines` service as a service file (`services/machines.dks`): the crate `dkrt-svc-machines` over the `dkc_*` imports, the hooks of the machine framework (`hooks.rs`),
//! the click flow's firmware calls and the exports `dk_machine_param_get` and `dk_machine_param_set` (`fw.rs`), the native pages over the firmware (`native.rs`), the two builder calls that take a callback (`builder.rs`), the list of all exports (`gen_exports.rs`, written by `patchkit gen`); the image table `machines_info` is bound by `Provider::start_in` of the owner (`image_table::bind`)
//! (docs/plans/runtime-and-services.md section 13.2, R12-6).
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

use dkrt_sdk::records::KINDS_MACHINES;
use dkrt_svc_machines::machines::Machines;

pub mod builder;
pub mod clock;
pub mod fw;
#[rustfmt::skip]
mod gen_exports;
#[rustfmt::skip]
mod gen_hooks;
pub mod glyph;
mod guard;
mod hooks;
pub mod native;
pub mod playhead;
pub mod source_pages;

#[cfg(not(feature = "peer-audio"))]
dkrt_svc_rt::service!(
    Machines,
    "machines",
    &KINDS_MACHINES,
    parts = [Records, Dsp, Tick, Describe, State],
    hooks = [..gen_hooks::hook_words],
    fills = [],
    patches = [("cf.page.hook.sound_param_set.knob", 4, glyph::knob_word)],
    exports = gen_exports::exports(),
    tick = fw::tick
);

#[cfg(feature = "peer-audio")]
dkrt_svc_rt::service!(
    Machines,
    "machines",
    &KINDS_MACHINES,
    parts = [Records, Processor, Tick, Describe, State],
    hooks = [..gen_hooks::hook_words],
    fills = [],
    patches = [
        ("cf.page.hook.sound_param_set.knob", 4, glyph::knob_word),
        (
            "cf.page.hook.source_pages.capacity",
            1,
            source_pages::capacity
        ),
    ],
    exports = gen_exports::exports(),
    tick = fw::tick
);
