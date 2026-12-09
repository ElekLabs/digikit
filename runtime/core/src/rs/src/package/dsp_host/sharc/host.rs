//! `SharcHost`: the SHARC variant of `DspHost`. It owns the area figures and the slot claims; the state of the loader itself is `DspState` (`DKRT_DSP`) and the column (`DKRT_DSP_RANGES`).

use super::slots::SlotClaims;
use super::step::{dequeue, fail_done, launch, loaded_done};
use crate::package::dsp_host::DspArea;
use dkrt_abi::dsp::Pending;
use dkrt_abi::link::Sequence;

pub struct SharcHost {
    area: DspArea,
    claims: SlotClaims,
}

impl SharcHost {
    pub const fn new() -> SharcHost {
        SharcHost {
            area: DspArea::new(),
            claims: SlotClaims::new(),
        }
    }

    pub(super) fn area(&self) -> &DspArea {
        &self.area
    }

    /// The first byte of the area for the slot words (0 without the link): the slot block lies directly below it.
    unsafe fn slot_area(&self) -> u32 {
        if super::have_link() {
            self.area.base()
        } else {
            0
        }
    }

    /// Claim the slots of a service file for record `rec` (index in the slot block, pc of its dispatch code), all or nothing.
    pub fn claim_slots(&mut self, rec: u8, slots: &[(u32, u32)]) -> Result<(), i32> {
        self.claims.install(rec, slots)
    }

    /// Drop the slot claim of `rec`.
    pub fn release_slots(&mut self, rec: u8) {
        self.claims.restore(rec)
    }

    /// Whether `rec` holds a slot claim.
    pub fn slots_claimed(&self, rec: u8) -> bool {
        self.claims.claimed(rec)
    }

    /// The sequence of zeros that clears the slots of `rec`, or `None` when no write of them was ever sent.
    pub unsafe fn clear_slots(&self, rec: u8) -> Option<Sequence> {
        self.claims.clear_sequence(rec, self.slot_area())
    }

    /// The write of the slots of `rec` (marks the claim as sent), or `None` when `rec` claims no slot.
    pub(super) unsafe fn write_slots(&mut self, rec: u8) -> Option<Sequence> {
        let area = self.slot_area();
        self.claims.sequence(rec, area)
    }

    /// Free bytes in the area and the largest free range.
    pub unsafe fn area_stats(&self) -> (u32, u32) {
        self.area.stats()
    }

    /// Hand a load over to the state machine: the CF side is complete and described by `p`; `place` has run for `p.rec`.
    pub unsafe fn launch(&self, p: Pending) {
        launch(p)
    }

    /// Take the load of record `rec` out of the queue behind the one in flight. False when `rec` is not waiting.
    pub unsafe fn dequeue(&self, rec: usize) -> bool {
        dequeue(rec)
    }

    /// The loader took the failed load's module down (`reclaimed`: it did, else the DSP state stays retained): finish the failure.
    pub unsafe fn fail_done(&self, reclaimed: bool, code: i32) {
        fail_done(reclaimed, code)
    }

    /// The loader listed the loaded module: start the next waiting load or go idle.
    pub unsafe fn loaded_done(&self) {
        loaded_done()
    }
}
