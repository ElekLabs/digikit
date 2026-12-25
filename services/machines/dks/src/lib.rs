//! The `machines` service as a service file (`services/machines.dks`): the crate `dkrt-svc-machines` over the `dkc_*` imports, the hooks of the machine framework (`hooks.rs`),
//! the click flow's firmware calls and the exports `dk_machine_param_get` and `dk_machine_param_set` (`fw.rs`), the native pages over the firmware (`native.rs`), the two builder calls that take a callback (`builder.rs`), the list of all exports (`gen_exports.rs`, written by `patchkit gen`); the image table `machines_info` is bound by `Provider::start_in` of the owner (`info::bind`)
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
    hooks = [
        ("cf.machine.hook.clone.5", hooks::mf_clone5),
        ("cf.machine.hook.param_code.args", hooks::mf_typearg),
        ("cf.machine.hook.srcpage", hooks::mf_srcpage),
        ("cf.machine.hook.group", hooks::mf_group),
        ("cf.machine.hook.type_page.count", hooks::mf_typemap0),
        ("cf.machine.hook.type_page.desc", hooks::mf_typemap1),
        ("cf.machine.hook.param_code.map", hooks::mf_typemap2),
        ("cf.machine.hook.type_reader.load", hooks::mf_reader),
        ("cf.machine.hook.owner_type_load", hooks::mf_owner),
        ("cf.machine.hook.frametype", hooks::mf_frametype),
        ("cf.machine.hook.list.getter", hooks::mf_list_getter),
        ("cf.page.hook.source_draw", hooks::mf_draw_hook),
        ("cf.page.hook.source_code", hooks::mf_code_hook),
        ("cf.page.hook.source_key", hooks::mf_key_hook),
        ("cf.page.hook.source_turn", hooks::mf_turn_hook),
    ],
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
    hooks = [
        ("cf.page.hook.source_draw", hooks::mf_draw_hook),
        ("cf.page.hook.source_code", hooks::mf_code_hook),
        ("cf.page.hook.source_key", hooks::mf_key_hook),
        ("cf.page.hook.source_turn", hooks::mf_turn_hook),
        ("cf.page.hook.source_multi", hooks::mf_multi_hook),
    ],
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
