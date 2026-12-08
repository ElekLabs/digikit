//! `Silence`: stage 1 of the trig pipeline, the combined skip mask the interrupt reads.
//!
//! The trig builder call hook runs in the per-tick interrupt, which may not enter the owner (the owner's busy state is a task-level rule). The mask therefore sits in a `Shared`
//! static, `DKRT_SEQ_SILENCE`, next to this type: the interrupt reads it in a masked section (`admits`), the owner writes it in one (`publish`, the only writer). The name is state a
//! device test reads by symbol (as `DKRT_FXS` of the fx service).
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::shared::Shared;

/// The tracks the mask covers (a pattern has 16).
pub const TRACKS: u32 = 16;

#[no_mangle]
static DKRT_SEQ_SILENCE: Shared<u16> = Shared::new(0);

pub struct Silence;

impl Silence {
    /// Make `mask` the one the interrupt reads (bit `t` set: track `t` is skipped). Idempotent. Only the owner calls it.
    pub(crate) fn publish<C: CoreApi>(core: &C, mask: u16) {
        DKRT_SEQ_SILENCE.with(core, |m| *m = mask);
    }

    /// Whether the trigs of `track` may go on: one masked section over one word, no owner, no allocation. A track outside the mask is never silenced.
    pub fn admits<C: CoreApi>(core: &C, track: u32) -> bool {
        track >= TRACKS || DKRT_SEQ_SILENCE.with(core, |m| *m >> track & 1 == 0)
    }
}

#[cfg(test)]
mod tests;
