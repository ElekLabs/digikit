//! `Regions`: the reservations of the memory: the pages that each one holds, its state and its place in the queue of fills. It runs no
//! fill: its user takes the next one (`start_next`), sends it and says how it ended (`settle`). The real memory and `FakeMemory` are two
//! users, so they reserve, queue and release by the same rules.
use crate::failed::Failed;
use crate::memory::{Fault, Refused, State};
use crate::pages::{Extent, Pages, HELD};
use crate::region::Region;
use crate::source::PAGE_BYTES;
use core::mem::MaybeUninit;
use core::ptr::addr_of_mut;

/// Regions that can be held at once.
pub const REGIONS: usize = HELD;

#[derive(Clone, Copy)]
struct Slot<S> {
    generation: u32,
    run: Extent,
    /// `Gone`: the slot is free.
    state: State,
    /// `Waiting`: the source of its fill and its place in the queue, once `queue` gave them.
    queued: Option<(S, u32)>,
    /// `Filling`: its pages go when the fill ends.
    released: bool,
}

pub struct Regions<S> {
    pages: Pages,
    slots: [Slot<S>; REGIONS],
    turns: u32,
    /// The receiver reported that it is dead: no fill works until a boot.
    dead: bool,
}

impl<S: Copy> Regions<S> {
    /// The regions of the range `[base, base + bytes)`, made where they live: they are too large for a task's stack. `false`, with
    /// `out` unmade, when the range is not usable.
    pub fn init_in(out: &mut MaybeUninit<Self>, base: u32, bytes: u32) -> bool {
        let Some(pages) = Pages::new(base, bytes) else {
            return false;
        };
        let p = out.as_mut_ptr();
        // SAFETY: each field is written whole through its own pointer, each slot on its own
        unsafe {
            addr_of_mut!((*p).pages).write(pages);
            let slots = addr_of_mut!((*p).slots).cast::<Slot<S>>();
            for i in 0..REGIONS {
                slots.add(i).write(Slot {
                    generation: 0,
                    run: Extent { start: 0, count: 0 },
                    state: State::Gone,
                    queued: None,
                    released: false,
                });
            }
            addr_of_mut!((*p).turns).write(0);
            addr_of_mut!((*p).dead).write(false);
        }
        true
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

    pub fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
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

    /// Put the fill of `region` from `source` in the queue. A region takes one source: a later call changes nothing.
    pub fn queue(&mut self, region: Region, source: S) -> Result<(), Refused> {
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

    pub fn state(&self, region: Region) -> State {
        self.held(region)
            .map_or(State::Gone, |i| self.slots[i].state)
    }

    /// Give `region` back. `true` when its fill runs: the user cancels it, and the pages go when it has ended (`settle`).
    pub fn release(&mut self, region: Region) -> bool {
        let Some(i) = self.held(region) else {
            return false;
        };
        if self.slots[i].state == State::Filling {
            self.slots[i].released = true;
            return true;
        }
        self.free(i);
        false
    }

    pub fn room(&self, also: &[Region]) -> u32 {
        let also = also.iter().filter_map(|&r| self.held(r));
        self.pages.longest(also.map(|i| self.slots[i].run)) * PAGE_BYTES as u32
    }

    /// The fill that has waited longest, now `Filling`: its source and its pages. Call only with no fill running.
    pub fn start_next(&mut self) -> Option<(S, Extent)> {
        // the one whose turn came first
        let mut next: Option<(usize, u32)> = None;
        for (i, slot) in self.slots.iter().enumerate() {
            let Some((_, turn)) = slot.queued.as_ref() else {
                continue;
            };
            let waited = self.turns.wrapping_sub(*turn);
            if slot.state == State::Waiting && next.is_none_or(|(_, longest)| waited > longest) {
                next = Some((i, waited));
            }
        }
        let slot = &mut self.slots[next?.0];
        let (source, _) = slot.queued?;
        slot.state = State::Filling;
        Some((source, slot.run))
    }

    /// The running fill ended: its region is ready, failed or, when it was released, gone.
    pub fn settle(&mut self, result: Result<(), Failed>) {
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

    /// The pages of `region`, for the fake that stores what a fill wrote.
    #[cfg(any(test, feature = "fake"))]
    pub fn run(&self, region: Region) -> Option<Extent> {
        self.held(region).map(|i| self.slots[i].run)
    }

    #[cfg(any(test, feature = "fake"))]
    pub fn held_count(&self) -> usize {
        self.slots.iter().filter(|s| s.state != State::Gone).count()
    }
}
