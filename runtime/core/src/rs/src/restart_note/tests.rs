//! The restart note in the selection record: the decision of the boot that settles it (pure), what a restart writes (one record write, no settings write), what a refusal leaves, and the
//! boot that clears the mark in its own counter write.
use super::*;
use crate::boot::{self, info};
use crate::fake_boot_env::FakeBootEnv;
use crate::fake_platform::FakePlatform;
use crate::storage::layout::TEST_LAYOUT;
use crate::test_lock::LOCK;
use dkrt_abi::profiles;
use dkrt_sdk::store::Layout;
use std::vec::Vec;

const L: Layout = Layout {
    first: 1000,
    sectors: 4096,
};

#[test]
fn a_software_reset_status_says_the_restart_came_back() {
    assert_eq!(decide(Some(0x20)), Outcome::Worked);
}

#[test]
fn a_power_on_status_says_it_never_came_back() {
    assert_eq!(decide(Some(0x08)), Outcome::NeverCameBack);
}

#[test]
fn a_register_that_does_not_tell_the_two_apart_is_unknown_never_a_guess() {
    assert_eq!(decide(None), Outcome::Unknown, "unreadable");
    assert_eq!(
        decide(Some(0)),
        Outcome::Unknown,
        "cleared by an earlier stage"
    );
    assert_eq!(decide(Some(0x28)), Outcome::Unknown, "both bits");
    assert_eq!(decide(Some(0x10)), Outcome::Unknown, "another cause");
}

fn new_boot() {
    *crate::card::info() = crate::card::CardInfo {
        state: CARD_UNKNOWN,
        first_nonblank: u32::MAX,
        hash: 0,
        refused: 0,
        refused_range: 0,
        read_errors: 0,
        checked: 0,
        claims: 0,
        writes: 0,
        sectors: 0,
    };
    TEST_LAYOUT.with(|c| c.set(Some(L)));
    unsafe { *info() = core::mem::zeroed() };
}

unsafe fn held(f: &FakePlatform) -> Record {
    new_boot();
    match current_with(f) {
        Choice::Use { record, .. } => record,
        _ => panic!("the card holds a record"),
    }
}

/// A card whose record the first boot wrote (one counted boot), and the boot that made it.
unsafe fn booted_card() -> FakePlatform {
    let f = FakePlatform::new(profiles::ALL[0]);
    new_boot();
    boot::run(&FakeBootEnv::new(&f));
    f
}

fn writes(f: &FakePlatform) -> usize {
    f.writes.borrow().len()
}

/// The newest `RESTART_SETTLED` events since `before`, as (flags, args).
unsafe fn settled_since(before: u32) -> Vec<(u16, [u32; 5])> {
    let (_, newest) = crate::dlog::range();
    let mut out = Vec::new();
    let mut b = [0u8; 32];
    for seq in before + 1..=newest {
        assert!(crate::dlog::copy_event(seq, b.as_mut_ptr()));
        if u16::from_be_bytes([b[8], b[9]]) == logk::RESTART_SETTLED {
            let w = |i: usize| {
                u32::from_be_bytes([b[12 + 4 * i], b[13 + 4 * i], b[14 + 4 * i], b[15 + 4 * i]])
            };
            out.push((
                u16::from_be_bytes([b[10], b[11]]),
                [w(0), w(1), w(2), w(3), w(4)],
            ));
        }
    }
    out
}

#[test]
fn a_restart_makes_one_selection_write_and_no_settings_write() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = booted_card();
        let before = held(&f);
        let n = writes(&f);
        new_boot();
        assert_eq!(leave_with(&f, REASON_HOST), OK);
        let w = f.writes.borrow();
        assert_eq!(w.len() - n, 1, "exactly one write");
        assert!(
            w[n].0 == L.sel_a() || w[n].0 == L.sel_b(),
            "into a selection sector, not the settings copies"
        );
        drop(w);
        let after = held(&f);
        assert_eq!(after.restart_reason(), REASON_HOST);
        assert_eq!(
            (after.boot_counter, after.count, after.seq),
            (before.boot_counter, before.count, before.seq + 1),
            "the counter and the selection stay"
        );
        new_boot();
        assert_eq!(leave_with(&f, REASON_HOST), OK);
        assert_eq!(writes(&f) - n, 1, "marking again changes nothing");
    }
}

#[test]
fn a_restart_refused_after_the_note_leaves_the_flags_as_they_were() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = booted_card();
        let before = held(&f);
        new_boot();
        assert_eq!(leave_with(&f, REASON_API), OK);
        new_boot();
        assert_eq!(withdraw_with(&f), OK);
        let after = held(&f);
        assert_eq!(
            (after.flags, after.boot_counter, after.count),
            (before.flags, before.boot_counter, before.count)
        );
        let n = writes(&f);
        new_boot();
        assert_eq!(withdraw_with(&f), OK);
        assert_eq!(writes(&f), n, "withdrawing again writes nothing");
    }
}

#[test]
fn a_card_with_no_record_or_no_write_leaves_nothing_to_mark() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = FakePlatform::new(profiles::ALL[0]);
        new_boot();
        assert_eq!(leave_with(&f, REASON_API), OK);
        assert!(f.writes.borrow().is_empty(), "no record: no write");
    }
}

/// One boot after a restart with the reset status `rsr`: the card, the events it logged, and the record after.
unsafe fn boot_after_restart(f: &FakePlatform, rsr: Option<u8>) -> Vec<(u16, [u32; 5])> {
    f.rsr.set(rsr);
    new_boot();
    let (_, before) = crate::dlog::range();
    boot::run(&FakeBootEnv::new(f));
    settled_since(before)
}

#[test]
fn the_boot_after_a_restart_settles_it_and_clears_the_mark_in_its_counter_write() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = booted_card();
        new_boot();
        assert_eq!(leave_with(&f, REASON_MAILBOX), OK);
        let marked = held(&f);
        let n = writes(&f);
        let ev = boot_after_restart(&f, Some(0x20));
        assert_eq!(ev.len(), 1);
        let (flags, a) = ev[0];
        assert_eq!(flags >> logk::LEVEL_SHIFT & 7, logk::L_INFO);
        assert_eq!(
            (a[0], a[1], a[2], a[3], a[4]),
            (1, REASON_MAILBOX, marked.seq, RUNTIME_VERSION, 0x20)
        );
        assert_eq!(
            writes(&f) - n,
            1,
            "the boot's one counter write carries the clearing"
        );
        let after = held(&f);
        assert_eq!(
            (after.restart_reason(), after.boot_counter),
            (0, marked.boot_counter + 1),
            "cleared, and the boot counted as ever"
        );
        assert!(
            boot_after_restart(&f, Some(0x20)).is_empty(),
            "settled once"
        );
    }
}

#[test]
fn a_restart_that_never_came_back_is_a_kept_warning() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = booted_card();
        new_boot();
        leave_with(&f, REASON_HOST);
        let ev = boot_after_restart(&f, Some(0x08));
        let (flags, a) = ev[0];
        assert_eq!(flags >> logk::LEVEL_SHIFT & 7, logk::L_WARN);
        assert_ne!(
            flags & logk::F_KEEP,
            0,
            "kept for a test and a late debug module"
        );
        assert_eq!((a[0], a[1], a[4]), (2, REASON_HOST, 0x08));
    }
}

#[test]
fn an_unreadable_status_settles_as_unknown_with_no_register_value() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = booted_card();
        new_boot();
        leave_with(&f, REASON_API);
        let ev = boot_after_restart(&f, None);
        let (flags, a) = ev[0];
        assert_eq!(flags >> logk::LEVEL_SHIFT & 7, logk::L_INFO);
        assert_eq!((a[0], a[4]), (3, u32::MAX));
    }
}

#[test]
fn a_cold_start_with_no_mark_logs_nothing_and_a_boot_writes_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let f = booted_card();
        let n = writes(&f);
        assert!(boot_after_restart(&f, Some(0x08)).is_empty());
        assert_eq!(writes(&f) - n, 1, "the counter write, nothing more");
    }
}
