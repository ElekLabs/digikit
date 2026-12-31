use super::*;
use crate::fake_platform::FakePlatform;
use dkrt_abi::profiles;

#[test]
fn no_guard_in_the_image_reports_zeros_and_raises_nothing() {
    let f = FakePlatform::new(profiles::ALL[0]);
    let mut c = Clock::default();
    unsafe {
        assert_eq!(stats(&f), Stats::default());
        assert!(!c.tick(&f, 0));
    }
}

#[test]
fn the_words_are_the_adapters_in_the_adapters_order() {
    let f = FakePlatform::new(profiles::ALL[0]);
    f.guard_stats.set([1, 3, 2, 0x200000, 8, 0x101]);
    let s = unsafe { stats(&f) };
    assert_eq!((s.version, s.refused_writes, s.refused_erases), (1, 3, 2));
    assert_eq!(
        (s.last_sector, s.last_sectors, s.last_class_kind),
        (0x200000, 8, 0x101)
    );
    assert_eq!(s.words(), [1, 3, 2, 0x200000, 8, 0x101]);
    assert_eq!(s.refused(), 5);
}

#[test]
fn a_refusal_raises_one_event_with_the_last_request_and_the_totals() {
    let _g = crate::test_lock::LOCK.lock_with_package();
    let f = FakePlatform::new(profiles::ALL[0]);
    let mut c = Clock::default();
    let events = || unsafe { core::ptr::read_volatile(core::ptr::addr_of!(dlog::DKRT_LOG_COUNT)) };
    let last =
        || unsafe { (*core::ptr::addr_of!(dlog::DKRT_LOG))[(events() as usize - 1) % dlog::RING] };
    let before = events();
    f.guard_stats.set([1, 0, 0, 0, 0, 0]);
    unsafe {
        assert!(!c.tick(&f, 10), "a guard with no refusal raises nothing");
        f.guard_stats.set([1, 2, 1, 0x200000, 3, 0x100]);
        assert!(c.tick(&f, 20), "the first event needs no wait");
        assert_eq!(c.reported, 3);
        assert!(!c.tick(&f, 30), "the same count again: nothing new");
        assert_eq!(events(), before.wrapping_add(1));
        f.guard_stats.set([1, 2, 2, 0x180000, 1, 0x001]);
        assert!(
            c.tick(&f, 20 + COOLDOWN),
            "one event for all refusals since the last one, after the wait"
        );
    }
    assert_eq!(events(), before.wrapping_add(2));
    let e = last();
    assert_eq!(e.kind, logk::CARD_GUARD_REFUSED);
    assert_eq!(e.a, [0x180000, 1, 0x001, 2, 2]);
    assert_eq!(e.flags & logk::F_ERROR, logk::F_ERROR);
}

#[test]
fn a_writer_that_keeps_trying_raises_one_event_per_wait_not_one_per_pass() {
    let _g = crate::test_lock::LOCK.lock_with_package();
    let f = FakePlatform::new(profiles::ALL[0]);
    let mut c = Clock::default();
    let events = || unsafe { core::ptr::read_volatile(core::ptr::addr_of!(dlog::DKRT_LOG_COUNT)) };
    let before = events();
    let mut raised = 0;
    // 100 000 passes, a new refusal at every one, 5 passes per millisecond-ish: the clock rises by 1 per pass
    for pass in 0..100_000u32 {
        f.guard_stats.set([1, pass + 1, 0, 0x200000, 1, 0]);
        if unsafe { c.tick(&f, 1000 + pass) } {
            raised += 1;
        }
    }
    assert_eq!(
        raised,
        100_000 / COOLDOWN + 1,
        "one event at the start and one per window"
    );
    assert_eq!(events(), before.wrapping_add(raised));
    // what came during the last wait is reported by the next event, with the totals
    f.guard_stats.set([1, 100_001, 0, 0x200000, 1, 0]);
    assert!(!unsafe { c.tick(&f, 1000 + 100_000) });
    assert!(unsafe { c.tick(&f, 1000 + 100_000 + COOLDOWN) });
}

/// The statics of `tick` as a value, for the tests.
#[derive(Default)]
struct Clock {
    reported: u32,
    last: u32,
    raised: bool,
}
impl Clock {
    unsafe fn tick<P: Platform>(&mut self, p: &P, now: u32) -> bool {
        tick_with(p, &mut self.reported, &mut self.last, &mut self.raised, now)
    }
}
