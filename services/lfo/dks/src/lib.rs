//! The `lfo` service as a service file (`services/lfo.dks`): the crate `dkrt-svc-lfo` over the `dkc_*` imports (docs/plans/runtime-and-services.md section 13.2), its rows of the platform table `lfo_waves`
//! (the added waves) and the UI-task hooks of the MOD page (`hooks-ui.s`): the shape name and the tile vector of the graph (docs/plans/extension-model.md E6). The LFO tick runs no code of
//! the file. The WAVE maximum is no hook: the service writes the rows of the parameter table (its firmware words are `DKRT_LFO_FW` of `hooks-ui.s`, read by `Lfo::start`).
#![deny(clippy::fn_to_numeric_cast_any)]
// a host build (the assembly test of the runtime) has std; the file is `no_std` on the ColdFire
#![cfg_attr(target_arch = "m68k", no_std)]
#![cfg_attr(target_arch = "m68k", feature(asm_experimental_arch))]

use dkrt_sdk::records::KINDS_LFO;
pub use dkrt_svc_lfo::lfo::Lfo as Owner;

pub mod hooks;

dkrt_svc_rt::service!(
    Owner,
    "lfo",
    &KINDS_LFO,
    parts = [Records, Query],
    hooks = [
        ("cf.lfo.hook.wave_name", hooks::lfo_ui_name4),
        ("cf.lfo.hook.wave_name3", hooks::lfo_ui_name3, optional),
        ("cf.lfo.hook.graph_vec", hooks::lfo_ui_graph),
    ],
    fills = []
);
