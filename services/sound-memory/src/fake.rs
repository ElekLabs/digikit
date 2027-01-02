//! `FakeMemory`: a [`Memory`] without a link, for the tests of a caller. It reserves, queues and releases by the rules of the real one
//! (`Regions`) and fills when the test says: `finish` reads the whole source of the region that is filling. The contract tests
//! (`memory/tests.rs`) hold it to the real one.
use crate::failed::Failed;
use crate::memory::{Fault, Memory, Refused, State};
use crate::pages::Extent;
use crate::region::Region;
use crate::regions::Regions;
use crate::source::{Scratch, Source, PAGE_BYTES, SCRATCH_BYTES};
use dkrt_abi::core_api::CoreApi;
use std::boxed::Box;
use std::cell::{RefCell, RefMut};
use std::collections::BTreeMap;
use std::mem::MaybeUninit;
use std::rc::Rc;

struct Inner<S> {
    regions: Regions<S>,
    /// The running fill: the part of the real memory's job.
    filling: Option<(S, Extent)>,
    cancelled: bool,
    written: BTreeMap<u32, Box<[u8; PAGE_BYTES]>>,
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
        let mut regions = MaybeUninit::uninit();
        assert!(Regions::init_in(
            &mut regions,
            0x8053_1000,
            pages * PAGE_BYTES as u32
        ));
        FakeMemory(Rc::new(RefCell::new(Inner {
            // SAFETY: made above
            regions: unsafe { regions.assume_init() },
            filling: None,
            cancelled: false,
            written: BTreeMap::new(),
        })))
    }

    fn inner(&self) -> RefMut<'_, Inner<S>> {
        self.0.borrow_mut()
    }

    /// End the running fill: with `fault`, or by reading its source to the end. A released region goes either way. `false` when
    /// nothing is filling.
    pub fn finish(&self, fault: Option<Fault>) -> bool {
        self.end(fault.map(|fault| match fault {
            Fault::Read => Failed::Read,
            Fault::Rejected => Failed::Rejected,
            Fault::NoAnswer => Failed::NoAnswer,
        }))
    }

    /// End the running fill with a dead receiver: nothing can be reserved after it.
    pub fn die(&self) -> bool {
        self.end(Some(Failed::Dead))
    }

    fn end(&self, failed: Option<Failed>) -> bool {
        let mut inner = self.inner();
        let Some((source, run)) = inner.filling.take() else {
            return false;
        };
        let result = match failed {
            _ if inner.cancelled => Err(Failed::Cancelled),
            Some(failed) => Err(failed),
            None => inner.write(source, run),
        };
        inner.regions.settle(result);
        true
    }

    /// The `PAGE_BYTES` that a fill wrote at byte `offset` of `region`.
    pub fn page(&self, region: Region, offset: u32) -> Option<Box<[u8; PAGE_BYTES]>> {
        let inner = self.inner();
        let page = inner
            .regions
            .run(region)?
            .page(offset / PAGE_BYTES as u32)?;
        inner.written.get(&page).cloned()
    }

    /// The regions that are held.
    pub fn held(&self) -> usize {
        self.inner().regions.held_count()
    }
}

impl<S: Source> Inner<S> {
    /// What the real job does with a source, without the link.
    fn write(&mut self, mut source: S, run: Extent) -> Result<(), Failed> {
        let mut scratch = Box::new(Scratch([0; SCRATCH_BYTES]));
        let mut page = Box::new([0; PAGE_BYTES]);
        while let Some(index) = source
            .next_page(&mut scratch, &mut page)
            .map_err(|_| Failed::Read)?
        {
            let to = run.page(index).ok_or(Failed::Read)?;
            self.written.insert(to, page.clone());
        }
        Ok(())
    }
}

impl<S: Source> Memory for FakeMemory<S> {
    type Source = S;

    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
        self.inner().regions.reserve(bytes)
    }

    fn fill(&mut self, region: Region, source: S) -> Result<(), Refused> {
        self.inner().regions.queue(region, source)
    }

    fn state(&self, region: Region) -> State {
        self.inner().regions.state(region)
    }

    fn release(&mut self, region: Region) {
        let mut inner = self.inner();
        if inner.regions.release(region) {
            inner.cancelled = true;
        }
    }

    fn room(&self, also: &[Region]) -> u32 {
        self.inner().regions.room(also)
    }

    fn tick<C: CoreApi>(&mut self, _core: &C) {
        let mut inner = self.inner();
        if inner.filling.is_none() {
            inner.filling = inner.regions.start_next();
            inner.cancelled = false;
        }
    }
}
