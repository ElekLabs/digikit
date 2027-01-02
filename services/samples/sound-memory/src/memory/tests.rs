//! The contract of [`Memory`], run on the real memory (over the fake link) and on `FakeMemory`, so that a caller's tests over the fake
//! hold for the real one.
use super::*;
use crate::fill::FillJob;
use crate::link::FakeLink;
use crate::sound_memory::test_source::Bytes;
use crate::{FakeMemory, SoundMemory, PAGE_BYTES};
use dkrt_test_support::FakeCore;
use std::boxed::Box;

const PAGE: u32 = PAGE_BYTES as u32;

/// Run `check` on both memories, each with 16 pages and a step that lets the fill in flight end.
fn both(check: fn(&mut dyn Subject)) {
    let job: &'static FillJob<FakeLink, Bytes> = Box::leak(Box::new(FillJob::new()));
    job.connect(FakeLink::armed());
    check(&mut Real {
        core: FakeCore::new(),
        memory: SoundMemory::new(0x8053_1000, 16 * PAGE, job).unwrap(),
    });
    check(&mut Fake {
        core: FakeCore::new(),
        memory: FakeMemory::new(16),
    });
}

/// The memory's verbs and "the fill in flight ends", without the type.
trait Subject {
    fn reserve(&mut self, bytes: u32) -> Result<Region, Refused>;
    fn fill(&mut self, region: Region) -> Result<(), Refused>;
    fn state(&self, region: Region) -> State;
    fn release(&mut self, region: Region);
    fn room(&self, also: &[Region]) -> u32;
    fn tick(&mut self);
    fn work(&mut self);
}

struct Real {
    core: FakeCore,
    memory: SoundMemory<FakeLink, Bytes>,
}

struct Fake {
    core: FakeCore,
    memory: FakeMemory<Bytes>,
}

macro_rules! subject {
    ($of:ty, $work:expr) => {
        impl Subject for $of {
            fn reserve(&mut self, bytes: u32) -> Result<Region, Refused> {
                self.memory.reserve(bytes)
            }
            fn fill(&mut self, region: Region) -> Result<(), Refused> {
                self.memory
                    .fill(region, Bytes::pages(region.bytes().div_ceil(PAGE)))
            }
            fn state(&self, region: Region) -> State {
                self.memory.state(region)
            }
            fn release(&mut self, region: Region) {
                self.memory.release(region)
            }
            fn room(&self, also: &[Region]) -> u32 {
                self.memory.room(also)
            }
            fn tick(&mut self) {
                self.memory.tick(&self.core)
            }
            fn work(&mut self) {
                let work: fn(&mut $of) = $work;
                work(self)
            }
        }
    };
}

// a pump runs the step, the next one its end
subject!(Real, |s| {
    // SAFETY: the jobs of this core are the memory's
    unsafe {
        s.core.job_pump();
        s.core.job_pump();
    }
});
subject!(Fake, |s| {
    s.memory.finish(None);
});

#[test]
fn a_region_waits_fills_and_is_ready_one_fill_at_a_time() {
    both(|m| {
        let (a, b) = (m.reserve(2 * PAGE).unwrap(), m.reserve(PAGE).unwrap());
        assert_eq!(a.address(0) + 2 * PAGE / 4, b.address(0));
        m.fill(a).unwrap();
        m.fill(b).unwrap();
        assert_eq!([m.state(a), m.state(b)], [State::Waiting; 2]);
        m.tick();
        assert_eq!([m.state(a), m.state(b)], [State::Filling, State::Waiting]);
        m.work();
        m.tick();
        assert_eq!([m.state(a), m.state(b)], [State::Ready, State::Filling]);
        m.work();
        m.tick();
        assert_eq!(m.state(b), State::Ready);
    });
}

#[test]
fn a_released_region_is_gone_at_once_or_after_the_page_in_flight() {
    both(|m| {
        let (a, b) = (m.reserve(8 * PAGE).unwrap(), m.reserve(4 * PAGE).unwrap());
        m.fill(a).unwrap();
        m.fill(b).unwrap();
        m.tick();
        m.release(b);
        m.release(b);
        assert_eq!(m.state(b), State::Gone);
        assert_eq!(m.fill(b), Err(Refused::Gone));
        m.release(a);
        assert_eq!(m.state(a), State::Filling, "the worker still reads it");
        m.work();
        m.tick();
        assert_eq!(m.state(a), State::Gone);
        assert_eq!(m.room(&[]), 16 * PAGE);
    });
}

#[test]
fn full_too_large_and_fragmented_are_told_apart_by_room() {
    both(|m| {
        assert_eq!(m.reserve(0), Err(Refused::TooLarge));
        assert_eq!(m.reserve(16 * PAGE + 1), Err(Refused::TooLarge));
        let held: std::vec::Vec<_> = (0..4).map(|_| m.reserve(4 * PAGE).unwrap()).collect();
        assert_eq!(m.reserve(1), Err(Refused::Full));
        m.release(held[0]);
        m.release(held[2]);
        assert_eq!(m.room(&[]), 4 * PAGE);
        assert_eq!(m.reserve(5 * PAGE), Err(Refused::Full));
        assert_eq!(m.room(&[held[1]]), 12 * PAGE);
        m.release(held[1]);
        assert!(m.reserve(5 * PAGE).is_ok());
    });
}
