//! The effect guard: the fault sites of the effect rows, and the diagnostics the guard of `core/fx` writes.
use crate::dsp_rows::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::fault::{DIAG_WORDS, SITE_VOICE};
use dkrt_sdk::*;

pub(crate) unsafe fn attribute<C: CoreApi>(core: &C, site: u32, id: u32) -> Option<usize> {
    if site != SITE_VOICE {
        module_of_fx_table_row(core, id / ROW_BYTES)
    } else {
        None
    }
}

/// Words of the diagnostics block that the effect guard of `core/fx` writes (`dkrt_sdk::fault`): effect faults (16 bits) | row of the last fault (byte offset + 1) << 16,
/// and the effect row switched off last (byte offset + 1).
pub(crate) const D_FXFAULT: usize = 28;
pub(crate) const D_FXDIS: usize = 31;

/// What `diag` has logged already: the fault count and the row switched off last. The owner `Fx` holds it.
pub struct FxGuard {
    faults_seen: u32,
    disabled_seen: u32,
}

impl FxGuard {
    pub(crate) const fn new() -> FxGuard {
        FxGuard {
            faults_seen: 0,
            disabled_seen: 0,
        }
    }
}

/// The effect guard's words: a new fault is an `FX_FAULT`, a row switched off an `FX_DISABLED`, each with the source of the module that owns the row. The poll is a
/// second apart, so a burst is one event whose fault count says how many.
pub(crate) unsafe fn diag<C: CoreApi>(core: &C, g: &mut FxGuard, buf: &[u32; DIAG_WORDS]) {
    let faults = buf[D_FXFAULT] & 0xffff;
    if faults != g.faults_seen {
        g.faults_seen = faults;
        let off = (buf[D_FXFAULT] >> 16).wrapping_sub(1);
        fx_event(core, logk::FX_FAULT, off / ROW_BYTES, faults);
    }
    if buf[D_FXDIS] != g.disabled_seen {
        g.disabled_seen = buf[D_FXDIS];
        if buf[D_FXDIS] != 0 {
            fx_event(
                core,
                logk::FX_DISABLED,
                (buf[D_FXDIS] - 1) / ROW_BYTES,
                faults,
            );
        }
    }
}

pub(crate) unsafe fn fx_event<C: CoreApi>(core: &C, kind: u16, row: u32, faults: u32) {
    let src = match module_of_fx_table_row(core, row) {
        Some(m) => (m as u16 + 1) << logk::SOURCE_SHIFT,
        None => 0,
    };
    core.log(kind, logk::F_ERROR | src, [row, faults, 0, 0, 0]);
}
