use super::test_source::Bytes;
use super::*;
use crate::link::FakeLink;
use crate::{Fault, PAGE_BYTES};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{PH_IDLE, PH_RETAINED};
use dkrt_test_support::FakeCore;
use std::boxed::Box;

const PAGE: u32 = PAGE_BYTES as u32;

struct Rig {
    core: FakeCore,
    link: FakeLink,
    memory: SoundMemory<FakeLink, Bytes>,
}

fn rig() -> Rig {
    let job: &'static FillJob<FakeLink, Bytes> = Box::leak(Box::new(FillJob::new()));
    let link = FakeLink::armed();
    job.connect(link.clone());
    Rig {
        core: FakeCore::new(),
        link,
        memory: SoundMemory::new(0x8053_1000, 64 * PAGE, job).unwrap(),
    }
}

impl Rig {
    fn filled(&mut self, pages: u32) -> Region {
        let region = self.memory.reserve(pages * PAGE).unwrap();
        self.memory.fill(region, Bytes::pages(pages)).unwrap();
        region
    }

    /// UI passes and worker steps until `region` is neither waiting nor filling.
    fn run(&mut self, region: Region) -> State {
        for _ in 0..10 {
            self.memory.tick(&self.core);
            // SAFETY: the jobs of this core are the memory's
            unsafe { self.core.job_pump() };
        }
        self.memory.state(region)
    }
}

#[test]
fn the_pages_of_a_source_land_in_the_region() {
    let mut r = rig();
    let first = r.filled(1);
    let region = r.filled(3);
    assert_eq!(r.run(region), State::Ready);
    assert_eq!(r.memory.state(first), State::Ready);
    let received = r.link.receiver();
    // the region starts after the first one
    for (page, byte) in [(1, 0u8), (2, 1), (3, 2)] {
        assert!(received.pages[&page].iter().all(|&b| b == byte));
    }
    assert_eq!(
        received.tags,
        [0xd010_0000, 0xd020_0001, 0xd030_0002, 0xd040_0003]
    );
}

#[test]
fn a_lost_acknowledgement_sends_the_page_again() {
    let mut r = rig();
    r.link.receiver().silent_from_page = Some((2, 80_000));
    let region = r.filled(4);
    assert_eq!(r.run(region), State::Ready);
    let received = r.link.receiver();
    assert_eq!((received.tags.len(), received.count), (5, 4));
}

#[test]
fn a_release_during_a_fill_sends_no_further_page_and_frees_it() {
    let mut r = rig();
    let all = r.memory.room(&[]);
    let region = r.filled(4);
    r.memory.tick(&r.core);
    r.memory.release(region);
    assert_eq!(r.memory.state(region), State::Filling);
    assert_eq!(r.run(region), State::Gone);
    assert_eq!(r.memory.room(&[]), all);
    assert!(r.link.receiver().tags.is_empty());
    let next = r.filled(1);
    assert_eq!(r.run(next), State::Ready);
}

#[test]
fn a_fault_fails_that_fill_and_the_next_one_works() {
    let mut r = rig();
    r.link.receiver().reject = true;
    let rejected = r.filled(2);
    assert_eq!(r.run(rejected), State::Failed(Fault::Rejected));
    // after some pages went out: the receiver has counted them, and the next fill goes on from there
    let bad = r.memory.reserve(8 * PAGE).unwrap();
    r.memory.fill(bad, Bytes::failing(8, 3)).unwrap();
    assert_eq!(r.run(bad), State::Failed(Fault::Read));
    r.link.receiver().drop = 100;
    let lost = r.filled(1);
    assert_eq!(r.run(lost), State::Failed(Fault::NoAnswer));
    r.link.receiver().drop = 0;
    let good = r.filled(1);
    assert_eq!(r.run(good), State::Ready);
}

#[test]
fn a_dead_receiver_fails_the_fill_and_refuses_new_regions() {
    let mut r = rig();
    r.link.receiver().status = 3;
    let region = r.filled(1);
    assert_eq!(r.run(region), State::Failed(Fault::NoAnswer));
    assert_eq!(r.memory.reserve(1), Err(Refused::NoAnswer));
}

#[test]
fn a_released_and_reserved_slot_does_not_answer_the_old_region() {
    let mut r = rig();
    let old = r.filled(1);
    r.memory.release(old);
    let new = r.memory.reserve(PAGE).unwrap();
    assert_eq!(r.memory.state(old), State::Gone);
    r.memory.release(old);
    assert_eq!(r.memory.state(new), State::Waiting);
}

#[test]
fn a_fill_asked_for_before_the_dsp_code_stands_waits_for_the_loader() {
    let mut r = rig();
    // a load at boot: the ColdFire part of the file runs, its receiver is not in the DSP yet, so nothing answers
    r.core.dsp().phase = PH_SEND;
    r.link.receiver().status = 0;
    let region = r.filled(2);
    assert_eq!(r.run(region), State::Waiting);
    r.core.dsp().phase = PH_ROWS;
    assert_eq!(r.run(region), State::Waiting);
    // installed: the receiver arms
    r.core.dsp().phase = PH_IDLE;
    r.link.receiver().status = 1;
    assert_eq!(r.run(region), State::Ready);
}

#[test]
fn a_release_while_the_loader_installs_sends_nothing() {
    let mut r = rig();
    let all = r.memory.room(&[]);
    r.core.dsp().phase = PH_SEND;
    let region = r.filled(2);
    r.run(region);
    r.memory.release(region);
    r.core.dsp().phase = PH_IDLE;
    assert_eq!(r.run(region), State::Gone);
    assert_eq!((r.memory.room(&[]), r.link.receiver().asks), (all, 0));
}

#[test]
fn a_fill_does_not_wait_for_a_loader_that_has_given_up() {
    let mut r = rig();
    r.core.dsp().phase = PH_RETAINED;
    r.link.receiver().status = 0;
    let region = r.filled(1);
    assert_eq!(r.run(region), State::Failed(Fault::NoAnswer));
}
