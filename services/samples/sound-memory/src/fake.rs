//! `FakeMemory`: a made-up [`Memory`] for the tests of a caller. It gives regions as the real one does and fills them when the test says:
//! `finish` reads the whole source of the region that is filling. The contract tests (`memory/tests.rs`) hold it to the real one.
use crate::memory::{Fault, Memory, Refused, State};
use crate::pages::{Extent, Pages, HELD};
use crate::region::Region;
use crate::source::{Scratch, Source, PAGE_BYTES, SCRATCH_BYTES};
use dkrt_abi::core_api::CoreApi;
use std::boxed::Box;
use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::vec::Vec;

struct Held<S> {
    region: Region,
    run: Extent,
    state: State,
    source: Option<S>,
    released: bool,
}

struct Inner<S> {
    pages: Pages,
    held: Vec<Held<S>>,
    queue: VecDeque<Region>,
    written: BTreeMap<u32, Box<[u8; PAGE_BYTES]>>,
    generation: u32,
    dead: bool,
}

/// A handle to one fake memory: the caller under test holds one clone, the test another.
pub struct FakeMemory<S>(Rc<RefCell<Inner<S>>>);

impl<S> Clone for FakeMemory<S> {
    fn clone(&self) -> Self {
        FakeMemory(self.0.clone())
    }
}

impl<S: Source> FakeMemory<S> {
    /// A memory of `pages` pages.
    pub fn new(pages: u32) -> Self {
        let pages = Pages::new(0x8053_1000, pages * PAGE_BYTES as u32).unwrap();
        FakeMemory(Rc::new(RefCell::new(Inner {
            pages,
            held: Vec::new(),
            queue: VecDeque::new(),
            written: BTreeMap::new(),
            generation: 0,
            dead: false,
        })))
    }

    fn inner(&self) -> RefMut<'_, Inner<S>> {
        self.0.borrow_mut()
    }

    /// End the fill in flight: with `fault`, or by reading its source to the end. A released region goes either way. `false` when
    /// nothing is filling.
    pub fn finish(&self, fault: Option<Fault>) -> bool {
        let mut inner = self.inner();
        let Some(i) = inner.held.iter().position(|h| h.state == State::Filling) else {
            return false;
        };
        if inner.held[i].released {
            inner.free(i);
            return true;
        }
        let first = inner.held[i].run.start;
        let mut source = inner.held[i].source.take().unwrap();
        let state = match fault {
            Some(fault) => State::Failed(fault),
            None => {
                let mut scratch = Box::new(Scratch([0; SCRATCH_BYTES]));
                let mut page = Box::new([0; PAGE_BYTES]);
                loop {
                    match source.next_page(&mut scratch, &mut page) {
                        Ok(Some(index)) => {
                            inner.written.insert(first + index, page.clone());
                        }
                        Ok(None) => break State::Ready,
                        Err(_) => break State::Failed(Fault::Read),
                    }
                }
            }
        };
        inner.dead |= fault == Some(Fault::NoAnswer);
        inner.held[i].state = state;
        true
    }

    /// The `PAGE_BYTES` that a fill wrote at byte `offset` of `region`.
    pub fn page(&self, region: Region, offset: u32) -> Option<Box<[u8; PAGE_BYTES]>> {
        let inner = self.inner();
        let first = inner.held.iter().find(|h| h.region == region)?.run.start;
        inner
            .written
            .get(&(first + offset / PAGE_BYTES as u32))
            .cloned()
    }

    /// The regions that are held.
    pub fn held(&self) -> usize {
        self.inner().held.len()
    }
}

impl<S> Inner<S> {
    fn free(&mut self, i: usize) {
        let h = self.held.remove(i);
        self.pages.put(h.run);
    }

    fn find(&self, region: Region) -> Option<usize> {
        self.held.iter().position(|h| h.region == region)
    }
}

impl<S: Source> Memory for FakeMemory<S> {
    type Source = S;

    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
        let mut inner = self.inner();
        if inner.dead {
            return Err(Refused::NoAnswer);
        }
        let count = bytes.div_ceil(PAGE_BYTES as u32);
        if count == 0 || count > inner.pages.total() {
            return Err(Refused::TooLarge);
        }
        if inner.held.len() >= HELD {
            return Err(Refused::Full);
        }
        let start = inner.pages.take(count).ok_or(Refused::Full)?;
        inner.generation += 1;
        let region = Region {
            slot: 0,
            generation: inner.generation,
            address: inner.pages.address(start),
            bytes,
        };
        inner.held.push(Held {
            region,
            run: Extent { start, count },
            state: State::Waiting,
            source: None,
            released: false,
        });
        Ok(region)
    }

    fn fill(&mut self, region: Region, source: S) -> Result<(), Refused> {
        let mut inner = self.inner();
        let i = inner.find(region).ok_or(Refused::Gone)?;
        let h = &mut inner.held[i];
        if h.released {
            return Err(Refused::Gone);
        }
        if h.state == State::Waiting && h.source.is_none() {
            h.source = Some(source);
            inner.queue.push_back(region);
        }
        Ok(())
    }

    fn state(&self, region: Region) -> State {
        let inner = self.inner();
        inner
            .find(region)
            .map_or(State::Gone, |i| inner.held[i].state)
    }

    fn release(&mut self, region: Region) {
        let mut inner = self.inner();
        let Some(i) = inner.find(region) else { return };
        if inner.held[i].state == State::Filling {
            inner.held[i].released = true;
        } else {
            inner.free(i);
        }
    }

    fn room(&self, also: &[Region]) -> u32 {
        let inner = self.inner();
        let also = also.iter().filter_map(|&r| inner.find(r));
        inner.pages.longest(also.map(|i| inner.held[i].run)) * PAGE_BYTES as u32
    }

    fn tick<C: CoreApi>(&mut self, _core: &C) {
        let mut inner = self.inner();
        if inner.held.iter().any(|h| h.state == State::Filling) {
            return;
        }
        while let Some(region) = inner.queue.pop_front() {
            if let Some(i) = inner.find(region) {
                inner.held[i].state = State::Filling;
                return;
            }
        }
    }
}
