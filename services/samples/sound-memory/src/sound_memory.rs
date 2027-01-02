//! `SoundMemory`: the memory over the link. It holds the regions and their pages, queues the fills and runs one at a time on the worker
//! task (`FillJob`). Nothing else resets the range. Every method runs on the UI task.
use crate::fill::{Failed, FillJob, Order};
use crate::link::Link;
use crate::memory::{Fault, Memory, Refused, State};
use crate::pages::{Extent, Pages, HELD};
use crate::region::Region;
use crate::source::{Source, PAGE_BYTES};
use dkrt_abi::core_api::CoreApi;

/// Regions that can be held at once.
pub const REGIONS: usize = HELD;

#[derive(Clone, Copy)]
struct Slot<S> {
    generation: u32,
    run: Extent,
    /// `Gone`: the slot is free.
    state: State,
    /// `Waiting`: the source of its fill and its place in the queue, once `fill` gave them.
    queued: Option<(S, u32)>,
    /// `Filling`: its pages go when the job ends.
    released: bool,
}

pub struct SoundMemory<L: Link + 'static, S: Source + 'static> {
    pages: Pages,
    slots: [Slot<S>; REGIONS],
    turns: u32,
    /// The receiver reported that it is dead: no fill works until a boot.
    dead: bool,
    job: &'static FillJob<L, S>,
}

impl<L: Link, S: Source> SoundMemory<L, S> {
    /// A memory over the range `[base, base + bytes)`; `None` when the range is not usable.
    pub fn new(base: u32, bytes: u32, job: &'static FillJob<L, S>) -> Option<Self> {
        Some(SoundMemory {
            pages: Pages::new(base, bytes)?,
            slots: [const {
                Slot {
                    generation: 0,
                    run: Extent { start: 0, count: 0 },
                    state: State::Gone,
                    queued: None,
                    released: false,
                }
            }; REGIONS],
            turns: 0,
            dead: false,
            job,
        })
    }

    /// The slot of `region`, while it is held.
    fn held(&self, region: Region) -> Option<usize> {
        let i = usize::from(region.slot);
        let slot = self.slots.get(i)?;
        (slot.generation == region.generation && slot.state != State::Gone).then_some(i)
    }

    fn free(&mut self, i: usize) {
        self.pages.put(self.slots[i].run);
        self.slots[i].state = State::Gone;
    }

    /// The job ended: its region is ready, failed or, when it was released, gone.
    fn settle(&mut self, result: Result<(), Failed>) {
        self.dead |= result == Err(Failed::Dead);
        let Some(i) = self.slots.iter().position(|s| s.state == State::Filling) else {
            return;
        };
        if self.slots[i].released {
            self.free(i);
            return;
        }
        self.slots[i].state = match result {
            Ok(()) => State::Ready,
            Err(Failed::Rejected) => State::Failed(Fault::Rejected),
            // a cancel is a release, and a released region has gone above
            Err(Failed::Read | Failed::Cancelled) => State::Failed(Fault::Read),
            Err(Failed::NoAnswer | Failed::Dead) => State::Failed(Fault::NoAnswer),
        };
    }

    /// Start the fill that has waited longest.
    fn start<C: CoreApi>(&mut self, core: &C) {
        let now = self.turns;
        let next = (0..REGIONS)
            .filter_map(|i| {
                let slot = &self.slots[i];
                let (source, turn) = slot.queued.filter(|_| slot.state == State::Waiting)?;
                Some((i, source, now.wrapping_sub(turn)))
            })
            .max_by_key(|&(_, _, waited)| waited);
        let Some((i, source, _)) = next else { return };
        let order = Order {
            source,
            first_page: self.slots[i].run.start,
        };
        self.slots[i].state = if self.job.post(core, order) {
            State::Filling
        } else {
            State::Failed(Fault::Read)
        };
    }
}

impl<L: Link, S: Source> Memory for SoundMemory<L, S> {
    type Source = S;

    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
        if self.dead {
            return Err(Refused::NoAnswer);
        }
        let count = bytes.div_ceil(PAGE_BYTES as u32);
        if count == 0 || count > self.pages.total() {
            return Err(Refused::TooLarge);
        }
        let i = self
            .slots
            .iter()
            .position(|s| s.state == State::Gone)
            .ok_or(Refused::Full)?;
        let start = self.pages.take(count).ok_or(Refused::Full)?;
        // 0 is no region; a slot would have to be reserved 4 billion times for an old ticket to fit again
        let generation = self.slots[i].generation.wrapping_add(1).max(1);
        self.slots[i] = Slot {
            generation,
            run: Extent { start, count },
            state: State::Waiting,
            queued: None,
            released: false,
        };
        Ok(Region {
            slot: i as u16,
            generation,
            address: self.pages.address(start),
            bytes,
        })
    }

    fn fill(&mut self, region: Region, source: S) -> Result<(), Refused> {
        let i = self.held(region).ok_or(Refused::Gone)?;
        let slot = &mut self.slots[i];
        if slot.released {
            return Err(Refused::Gone);
        }
        if slot.state == State::Waiting && slot.queued.is_none() {
            self.turns = self.turns.wrapping_add(1);
            slot.queued = Some((source, self.turns));
        }
        Ok(())
    }

    fn state(&self, region: Region) -> State {
        self.held(region)
            .map_or(State::Gone, |i| self.slots[i].state)
    }

    fn release(&mut self, region: Region) {
        let Some(i) = self.held(region) else { return };
        if self.slots[i].state == State::Filling {
            self.slots[i].released = true;
            self.job.cancel();
        } else {
            self.free(i);
        }
    }

    fn room(&self, also: &[Region]) -> u32 {
        let also = also.iter().filter_map(|&r| self.held(r));
        self.pages.longest(also.map(|i| self.slots[i].run)) * PAGE_BYTES as u32
    }

    fn tick<C: CoreApi>(&mut self, core: &C) {
        if let Some(result) = self.job.take() {
            self.settle(result);
        }
        if self.job.idle() {
            self.start(core);
        }
    }
}

#[cfg(test)]
pub(crate) mod test_source;
#[cfg(test)]
mod tests;
