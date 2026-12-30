//! `Silence`: stage 1 of the trig pipeline, the combined skip mask the interrupt reads.
//!
//! The trig builder call hook runs in the per-tick interrupt, which may not enter the owner (the owner's busy state is a task-level rule). The mask therefore sits in a `Shared` of its own in `TrigState`: the interrupt
//! reads it in a masked section (`admits`), `TrackSkips` writes it in one (`publish`, the only writer).
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::shared::Shared;

/// The tracks the word covers. The owner refuses a bit at or above the device's voice-track count, so a track the device lacks (or the FX track of a device that has one) is never set here.
pub const MASK_BITS: u32 = u16::BITS;

pub struct Silence(Shared<u16>);

impl Silence {
    pub(crate) const fn new() -> Silence {
        Silence(Shared::new(0))
    }

    /// Make `mask` the one the interrupt reads (bit `t` set: track `t` is skipped). Idempotent.
    pub(super) fn publish<C: CoreApi>(&self, core: &C, mask: u16) {
        self.0.with(core, |m| *m = mask);
    }

    /// Whether the trigs of `track` may go on: one masked section over one word, no owner, no allocation. A track outside the word is never silenced.
    pub fn admits<C: CoreApi>(&self, core: &C, track: u32) -> bool {
        track >= MASK_BITS || self.0.with(core, |m| *m >> track & 1 == 0)
    }
}

#[cfg(test)]
mod tests;
