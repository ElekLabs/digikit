use super::*;
use dkrt_abi::provider::{ConsumerId, Payloads, Step};

/// An owner that takes a payload over three calls (two `Pending`), keeps the first body it saw and refuses kind 9.
#[derive(Default)]
struct Slow {
    calls: u32,
    first_body: Vec<u8>,
    later_bodies: u32,
    retired: Vec<u8>,
}

impl Provider<FakeCore> for Slow {
    fn start_in(_: &FakeCore, slot: &mut core::mem::MaybeUninit<Slow>) -> Result<(), Status> {
        slot.write(Slow::default());
        Ok(())
    }
}

impl Payloads<FakeCore> for Slow {
    fn check(&mut self, _: &FakeCore, kind: u16, _: &[u8], _: ConsumerId) -> Result<(), Status> {
        if kind == 9 {
            Err(dkrt_sdk::E_FORMAT)
        } else {
            Ok(())
        }
    }
    fn install(
        &mut self,
        _: &FakeCore,
        _: u16,
        body: Option<&[u8]>,
        _: ConsumerId,
    ) -> Result<Step, Status> {
        match body {
            Some(b) => self.first_body = b.to_vec(),
            None => self.later_bodies += 1,
        }
        self.calls += 1;
        Ok(if self.calls < 3 {
            Step::Pending
        } else {
            Step::Done
        })
    }
    fn retire(&mut self, _: &FakeCore, who: ConsumerId) -> Step {
        self.retired.push(who.get());
        Step::Done
    }
}

#[test]
fn a_payload_goes_through_the_part_table_with_its_body_on_the_first_call_only() {
    let _lock = crate::contract::locked();
    let core = FakeCore::new();
    let started = RowBuilder::<Slow>::new("slow")
        .payloads()
        .start(&core)
        .unwrap();
    let h = &started.handle;
    assert!(h.has_payloads());
    let c = cptr(&core);
    unsafe {
        assert_eq!(h.payload_check(c, 1, b"x", 4), 0);
        assert_eq!(h.payload_check(c, 9, b"x", 4), dkrt_sdk::E_FORMAT);
        assert_eq!(h.payload_install(c, 1, Some(b"abc"), 4), Ok(Step::Pending));
        assert_eq!(h.payload_install(c, 1, None, 4), Ok(Step::Pending));
        assert_eq!(h.payload_install(c, 1, None, 4), Ok(Step::Done));
        assert_eq!(h.payload_retire(c, 4), Step::Done);
        let slow = &*(h.instance() as *const Slow);
        assert_eq!(slow.first_body, b"abc");
        assert_eq!(slow.later_bodies, 2);
        assert_eq!(slow.retired, [4]);
    }
}

#[test]
fn a_fresh_start_places_its_owner_at_the_same_device_addresses() {
    let _lock = crate::contract::locked();
    let range = || {
        let core = FakeCore::new();
        // another object placed first would move the owner; the same order gives the same range
        let started = RowBuilder::<Slow>::new("slow").start(&core).unwrap();
        let range = started.owner_range(&core);
        started.stop(&core);
        range
    };
    let (one, two) = (range(), range());
    assert_eq!(one, two);
    assert_eq!(
        (one.end - one.start) as usize,
        core::mem::size_of::<Slow>(),
        "the owner object is the range"
    );
}

#[test]
#[should_panic(expected = "without the lock of the service statics")]
fn a_service_start_without_the_lock_is_refused() {
    let core = FakeCore::new();
    let _ = start_boxed::<Slow>(&core);
}

/// An owner whose `Drop` converts its own address, as a service that unregisters itself would.
struct Asks(std::rc::Rc<std::cell::Cell<u32>>);

impl Provider<FakeCore> for Asks {
    fn start_in(_: &FakeCore, slot: &mut core::mem::MaybeUninit<Asks>) -> Result<(), Status> {
        slot.write(Asks(Default::default()));
        Ok(())
    }
}

impl Drop for Asks {
    fn drop(&mut self) {
        self.0
            .set(dkrt_abi::dev_addr::DevAddr::of_ptr(self as *const Asks).get());
    }
}

#[test]
fn an_owner_box_runs_the_drop_of_the_owner_before_it_ends_the_placement() {
    let _lock = crate::contract::locked();
    let core = FakeCore::new();
    let owner = start_boxed::<Asks>(&core).unwrap();
    let seen = owner.0.clone();
    let range = core
        .addresses()
        .range_of(&*owner as *const Asks as *const u8)
        .unwrap();
    core.within(|| drop(owner));
    assert_eq!(
        seen.get(),
        range.start,
        "the owner's Drop still had its address"
    );
}
