//! `SoundMemory`: the memory over the link. Its regions (`Regions`) say which fill is next; the fills run one at a time on the worker
//! task (`FillJob`). Nothing else resets the range. Every method runs on the UI task.
use crate::failed::Failed;
use crate::fill::{FillJob, Order};
use crate::link::Link;
use crate::memory::{Memory, Refused, State};
use crate::region::Region;
use crate::regions::Regions;
use crate::source::Source;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{PH_ROWS, PH_SEND};

pub struct SoundMemory<L: Link + 'static, S: Source + 'static> {
    regions: Regions<S>,
    job: &'static FillJob<L, S>,
}

impl<L: Link, S: Source> SoundMemory<L, S> {
    /// A memory over the range `[base, base + bytes)`, made where it lives: its regions are too large for a task's stack. `false`,
    /// with `out` unmade, when the range is not usable.
    pub fn init_in(
        out: &mut MaybeUninit<Self>,
        base: u32,
        bytes: u32,
        job: &'static FillJob<L, S>,
    ) -> bool {
        let p = out.as_mut_ptr();
        // SAFETY: each field is written whole through its own pointer; a `MaybeUninit` may view an unmade field
        unsafe {
            if !Regions::init_in(
                &mut *addr_of_mut!((*p).regions).cast::<MaybeUninit<Regions<S>>>(),
                base,
                bytes,
            ) {
                return false;
            }
            addr_of_mut!((*p).job).write(job);
        }
        true
    }

    /// As `init_in`, by value, for a host.
    pub fn new(base: u32, bytes: u32, job: &'static FillJob<L, S>) -> Option<Self> {
        let mut out = MaybeUninit::uninit();
        // SAFETY: made when `init_in` says so
        Self::init_in(&mut out, base, bytes, job).then(|| unsafe { out.assume_init() })
    }
}

impl<L: Link, S: Source> Memory for SoundMemory<L, S> {
    type Source = S;

    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
        self.regions.reserve(bytes)
    }

    fn fill(&mut self, region: Region, source: S) -> Result<(), Refused> {
        self.regions.queue(region, source)
    }

    fn state(&self, region: Region) -> State {
        self.regions.state(region)
    }

    fn release(&mut self, region: Region) {
        if self.regions.release(region) {
            self.job.cancel();
        }
    }

    fn room(&self, also: &[Region]) -> u32 {
        self.regions.room(also)
    }

    fn tick<C: CoreApi>(&mut self, core: &C) {
        if let Some(result) = self.job.take() {
            self.regions.settle(result);
        }
        // The receiver is DSP code that the runtime installs, at boot after the ColdFire part of this file already runs. While the
        // loader installs, nothing would answer: the region stays waiting. The loader ends each load, in time or with a failure.
        if !self.job.idle() || matches!(core.dsp().phase, PH_SEND | PH_ROWS) {
            return;
        }
        let Some((source, run)) = self.regions.start_next() else {
            return;
        };
        if !self.job.post(core, Order { source, run }) {
            self.regions.settle(Err(Failed::Read));
        }
    }
}

#[cfg(test)]
pub(crate) mod test_source;
#[cfg(test)]
mod tests;
