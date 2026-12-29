//! The `Sampler`: the one owner of a run. It alone takes and gives back the timer and the memory of the table, on the UI task.
use core::ptr::NonNull;

use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::{E_BUSY, E_CONTRACT, E_NOMEM, E_NOT_FOUND, E_RANGE};

use crate::capture::Capture;
use crate::chip::Chip;
use crate::period::Period;
use crate::pit::Pit1;
use crate::wire::{self, Status};

/// A run: the timer as claimed and the block it samples into.
struct Run {
    pit: Pit1,
    capture: NonNull<Capture>,
    rate: u16,
}

pub struct Sampler<H: Chip> {
    chip: H,
    run: Option<Run>,
    /// Why there is no run.
    ended: Status,
    /// The last closed window; it counts on over runs, so that a reader never takes a new window for one it has.
    window: u32,
    rows: u16,
}

/// Run `f` with every interrupt masked.
fn masked<C: CoreApi, R>(core: &C, f: impl FnOnce() -> R) -> R {
    let sr = core.irq_mask();
    let result = f();
    core.irq_restore(sr);
    result
}

impl<H: Chip> Sampler<H> {
    pub const fn new(chip: H) -> Self {
        Self {
            chip,
            run: None,
            ended: Status::Off,
            window: 0,
            rows: 0,
        }
    }

    fn capture(run: &Run) -> &Capture {
        // SAFETY: the block is this run's until `end` frees it, and a capture is atomics only
        unsafe { run.capture.as_ref() }
    }

    pub fn status(&self) -> Status {
        if self.run.is_some() {
            Status::Running
        } else {
            self.ended
        }
    }

    /// Start a run of `rate` samples a second, or change the rate of the one that runs.
    pub fn start<C: CoreApi>(&mut self, core: &C, rate: u16) -> Result<(), i32> {
        let period = Period::of(rate).ok_or(E_RANGE)?;
        if let Some(run) = &mut self.run {
            if Self::capture(run).lapsed() {
                self.end(core, Status::Lapsed);
            } else {
                run.rate = rate;
                Self::capture(run).set_rate(rate, period);
                return Ok(());
            }
        }
        let handler = self.chip.handler().ok_or(E_NOT_FOUND)?;
        let block = self.chip.alloc(size_of::<Capture>() as u32);
        let capture = NonNull::new(block.cast::<Capture>()).ok_or(E_NOMEM)?;
        // SAFETY: the block is large enough and aligned for a capture, and zero or any bytes are a value of its atomics
        let shared = unsafe { capture.as_ref() };
        shared.reset(rate, period);
        self.chip.publish(capture.as_ptr());
        let chip = &self.chip;
        let pit = masked(core, || {
            Pit1::claim(chip, chip.vector_table(), handler, shared.modulus())
        });
        let Some(pit) = pit else {
            self.chip.publish(core::ptr::null());
            // SAFETY: `block` is the one just taken, and nothing else has it
            unsafe { self.chip.free(block) };
            return Err(E_BUSY);
        };
        self.run = Some(Run { pit, capture, rate });
        self.rows = 0;
        Ok(())
    }

    /// Stop the run; with none this writes nothing.
    pub fn stop<C: CoreApi>(&mut self, core: &C) {
        self.end(core, Status::Off);
        self.ended = Status::Off;
    }

    fn end<C: CoreApi>(&mut self, core: &C, why: Status) {
        let Some(run) = self.run.take() else {
            return;
        };
        masked(core, || {
            run.pit.release(&self.chip);
            self.chip.publish(core::ptr::null());
        });
        // SAFETY: the run's block; the handler no longer has it (masked, unpublished above)
        unsafe { self.chip.free(run.capture.as_ptr().cast()) };
        self.ended = why;
        self.rows = 0;
    }

    /// Once per UI pass: end a run that nobody reads or that lost its timer.
    pub fn tick<C: CoreApi>(&mut self, core: &C) {
        let Some(run) = &self.run else {
            return;
        };
        // in this order: the handler stops the timer when the lease runs out
        let held = run.pit.held(&self.chip, false);
        if Self::capture(run).lapsed() {
            self.end(core, Status::Lapsed);
        } else if !held {
            self.end(core, Status::Lost);
        }
    }

    pub fn state(&self, out: &mut [u8]) -> Result<usize, i32> {
        if out.len() < wire::STATE_LEN {
            return Err(E_CONTRACT);
        }
        let rate = self.run.as_ref().map_or(0, |run| {
            Self::capture(run).renew(run.rate);
            run.rate
        });
        Ok(wire::put_state(out, self.status(), rate, self.window))
    }

    /// A page of the last closed window (see [`wire::OP_READ`]). Without a run it has no rows.
    pub fn read(&mut self, after: u32, first: u16, out: &mut [u8]) -> Result<usize, i32> {
        if out.len() < wire::PAGE_HEADER + wire::ROW {
            return Err(E_CONTRACT);
        }
        if first == 0 && self.window <= after {
            if let Some(run) = &self.run {
                self.rows = Self::capture(run).close() as u16;
                self.window = self.window.wrapping_add(1);
            }
        }
        self.state(out)?;
        let mut counts = Default::default();
        let mut sent = 0;
        if let Some(run) = &self.run {
            // no window closed in this run yet: the bank is empty
            let bank = Self::capture(run).closed_bank();
            counts = bank.counts();
            let rows = usize::from(self.rows.saturating_sub(first));
            let page = &mut out[wire::PAGE_HEADER..];
            for (i, row) in page
                .as_chunks_mut::<{ wire::ROW }>()
                .0
                .iter_mut()
                .take(rows)
                .enumerate()
            {
                wire::put_row(row, bank.row(usize::from(first) + i));
                sent += 1;
            }
        }
        wire::put_page_header(out, counts, self.rows, first);
        Ok(wire::PAGE_HEADER + sent * wire::ROW)
    }
}

#[cfg(test)]
mod tests;
