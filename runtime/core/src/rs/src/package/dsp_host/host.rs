//! `DspHost`: the owner of DSP code placement. One value per Loader, built once at boot; each verb is a `match` over the variants (SHARC today).

use crate::package::dsp_host::{Advance, SharcHost};
use crate::package::handlers::ServiceTable;
use dkrt_abi::dsp::{Job, Pending};
use dkrt_abi::link::Sequence;

pub(crate) enum DspHost {
    Sharc(SharcHost),
}

impl DspHost {
    /// The host of this device. A device image without the link stays the SHARC variant and answers `E_NO_DSP` from `check`, as before.
    pub const fn new() -> DspHost {
        DspHost::Sharc(SharcHost::new())
    }

    /// Validate the DSP section `[off, off + size)` of the staged file `f` for this runtime and image. Writes only `job`.
    pub unsafe fn check(
        &self,
        f: *const u8,
        off: u32,
        size: u32,
        file_size: u32,
        job: &mut Job,
    ) -> i32 {
        match self {
            DspHost::Sharc(h) => h.check(f, off, size, file_size, job),
        }
    }

    /// Reserve everything a module's DSP part needs. Nothing is sent yet. On an error nothing is left reserved.
    pub unsafe fn place(&self, rec: usize, job: &Job) -> i32 {
        match self {
            DspHost::Sharc(h) => h.place(rec, job),
        }
    }

    /// Undo a `place` that was never started (the CF side failed after it).
    pub unsafe fn cancel(&self, rec: usize) {
        match self {
            DspHost::Sharc(h) => h.cancel(rec),
        }
    }

    /// Hand a load over to the state machine: the CF side is complete and described by `p`; `place` has run for `p.rec`.
    pub unsafe fn launch(&self, p: Pending) {
        match self {
            DspHost::Sharc(h) => h.launch(p),
        }
    }

    /// Advance the load in progress by what is ready now. Called once per UI-loop pass.
    pub unsafe fn step(&mut self, l: ServiceTable) -> Advance {
        match self {
            DspHost::Sharc(h) => h.step(l),
        }
    }

    /// Take the load of record `rec` out of the queue behind the one in flight. False when `rec` is not waiting.
    pub unsafe fn dequeue(&self, rec: usize) -> bool {
        match self {
            DspHost::Sharc(h) => h.dequeue(rec),
        }
    }

    /// The loader took the failed load's module down (`reclaimed`: it did, else the DSP state stays retained): finish the failure.
    pub unsafe fn fail_done(&self, reclaimed: bool, code: i32) {
        match self {
            DspHost::Sharc(h) => h.fail_done(reclaimed, code),
        }
    }

    /// The loader listed the loaded module: start the next waiting load or go idle.
    pub unsafe fn loaded_done(&self) {
        match self {
            DspHost::Sharc(h) => h.loaded_done(),
        }
    }

    /// Invalidate the published DSP rows of `rec`; false while something still reads them (repeat). Releases nothing.
    pub unsafe fn quiesce(&self, rec: usize) -> bool {
        match self {
            DspHost::Sharc(h) => h.quiesce(rec),
        }
    }

    /// Release the range of `rec` after the caller has confirmed `quiesce` and the ColdFire drain.
    pub unsafe fn free(&self, rec: usize) {
        match self {
            DspHost::Sharc(h) => h.free(rec),
        }
    }

    /// `quiesce`, then `free`; an unreleasable module retains the DSP state for good.
    pub unsafe fn release(&self, rec: usize) -> bool {
        match self {
            DspHost::Sharc(h) => h.release(rec),
        }
    }

    /// The pc that a DSP entry has when the range of `rec` is placed (`entry`: byte offset of a text symbol in the file's DSP image).
    pub unsafe fn placed_pc(&self, rec: usize, entry: u32) -> u32 {
        match self {
            DspHost::Sharc(h) => h.placed_pc(rec, entry),
        }
    }

    /// Free bytes in the area and the largest free range.
    pub unsafe fn area_stats(&self) -> (u32, u32) {
        match self {
            DspHost::Sharc(h) => h.area_stats(),
        }
    }

    /// Claim the slots of a service file for record `rec` (index in the slot block, pc of its dispatch code), all or nothing.
    pub fn claim_slots(&mut self, rec: u8, slots: &[(u32, u32)]) -> Result<(), i32> {
        match self {
            DspHost::Sharc(h) => h.claim_slots(rec, slots),
        }
    }

    /// Drop the slot claim of `rec`.
    pub fn release_slots(&mut self, rec: u8) {
        match self {
            DspHost::Sharc(h) => h.release_slots(rec),
        }
    }

    /// Whether `rec` holds a slot claim.
    pub fn slots_claimed(&self, rec: u8) -> bool {
        match self {
            DspHost::Sharc(h) => h.slots_claimed(rec),
        }
    }

    /// The sequence of zeros that clears the slots of `rec`, or `None` when no write of them was ever sent.
    pub unsafe fn clear_slots(&self, rec: u8) -> Option<Sequence> {
        match self {
            DspHost::Sharc(h) => h.clear_slots(rec),
        }
    }
}
