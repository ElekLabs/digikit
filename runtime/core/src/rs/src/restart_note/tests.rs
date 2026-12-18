//! The restart note: the decision of the boot that settles it (pure), the note's bytes, and the settle over the real settings record on the host card.
use super::*;
use crate::fake_platform::FakePlatform;
use crate::settings::{self as rt, DKRT_SET};
use crate::store_tests::Fixture;
use core::ptr::addr_of_mut;
use dkrt_abi::profiles;
use std::vec::Vec;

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

#[test]
fn a_note_reads_back_and_a_foreign_value_does_not() {
    let n = Note {
        reason: 2,
        seq: 7,
        version: 0x0001_0203,
    };
    assert_eq!(Note::decode(&n.encode()), Some(n));
    let mut bad = n.encode();
    bad[0] ^= 1;
    assert_eq!(Note::decode(&bad), None, "magic");
    assert_eq!(Note::decode(&bad[..12]), None, "size");
}

/// A boot of the settings store (the state of a fresh start, then `load`), and the newest `RESTART_SETTLED` event: (flags, args).
unsafe fn boot_and_settle(rsr: Option<u8>) -> Option<(u16, [u32; 5])> {
    *addr_of_mut!(DKRT_SET) = rt::State::INITIAL;
    rt::load();
    settle_in_place(rsr)
}

/// `settle` over the record already in RAM (no reload), and the `RESTART_SETTLED` event it logged.
unsafe fn settle_in_place(rsr: Option<u8>) -> Option<(u16, [u32; 5])> {
    let (_, before) = crate::dlog::range();
    let p = FakePlatform::new(profiles::DT2);
    p.rsr.set(rsr);
    settle(&p);
    let (_, newest) = crate::dlog::range();
    let mut found = None;
    let mut b = [0u8; 32];
    for seq in before + 1..=newest {
        assert!(crate::dlog::copy_event(seq, b.as_mut_ptr()));
        if u16::from_be_bytes([b[8], b[9]]) == logk::RESTART_SETTLED {
            let w = |i: usize| {
                u32::from_be_bytes([b[12 + 4 * i], b[13 + 4 * i], b[14 + 4 * i], b[15 + 4 * i]])
            };
            found = Some((
                u16::from_be_bytes([b[10], b[11]]),
                [w(0), w(1), w(2), w(3), w(4)],
            ));
        }
    }
    found
}

unsafe fn left_note_on_card() {
    *addr_of_mut!(DKRT_SET) = rt::State::INITIAL;
    rt::load();
    assert_eq!(leave(REASON_HOST), OK);
    assert_eq!(
        rt::flush_if_dirty(),
        OK,
        "what the restart's settings step writes"
    );
}

fn key_present() -> bool {
    let mut v = [0u8; 32];
    unsafe { rt::get(KEY, &mut v) >= 0 }
}

#[test]
fn a_withdrawn_note_leaves_no_trace_for_the_next_boot_and_withdrawing_again_changes_nothing() {
    let _f = Fixture::new();
    unsafe {
        left_note_on_card();
        assert_eq!(withdraw(), OK);
        assert_eq!(withdraw(), OK, "no note: no change");
        assert_eq!(rt::flush_if_dirty(), OK);
        assert!(!key_present());
        assert!(
            boot_and_settle(Some(0x08)).is_none(),
            "a power cycle after the refused restart logs nothing"
        );
    }
}

#[test]
fn a_noted_restart_that_came_back_is_an_info_event_and_the_note_is_gone() {
    let _f = Fixture::new();
    unsafe {
        left_note_on_card();
        let (flags, a) = boot_and_settle(Some(0x20)).expect("an event");
        assert_eq!(flags & logk::F_ERROR, 0);
        assert_eq!(flags >> logk::LEVEL_SHIFT & 7, logk::L_INFO);
        assert_eq!(
            (a[0], a[1], a[3], a[4]),
            (1, REASON_HOST, RUNTIME_VERSION, 0x20)
        );
        assert!(!key_present(), "settled");
        assert!(
            boot_and_settle(Some(0x20)).is_none(),
            "settled once: the next boot logs nothing"
        );
    }
}

#[test]
fn a_noted_restart_that_never_came_back_is_a_warning_with_the_old_reason_and_seq() {
    let _f = Fixture::new();
    unsafe {
        crate::boot::info().seq = 41;
        left_note_on_card();
        let (flags, a) = boot_and_settle(Some(0x08)).expect("an event");
        assert_eq!(flags >> logk::LEVEL_SHIFT & 7, logk::L_WARN);
        assert_ne!(
            flags & logk::F_KEEP,
            0,
            "kept for a test and a late debug module"
        );
        assert_eq!((a[0], a[1], a[2], a[4]), (2, REASON_HOST, 41, 0x08));
    }
}

#[test]
fn an_unreadable_status_settles_as_unknown_with_no_register_value() {
    let _f = Fixture::new();
    unsafe {
        left_note_on_card();
        let (_, a) = boot_and_settle(None).expect("an event");
        assert_eq!((a[0], a[4]), (3, u32::MAX));
    }
}

#[test]
fn a_cold_start_with_no_note_logs_nothing_and_writes_nothing() {
    let _f = Fixture::new();
    unsafe {
        *addr_of_mut!(DKRT_SET) = rt::State::INITIAL;
        rt::load();
        let before: Vec<_> = crate::host_io::card(|c| c.log.clone());
        assert!(boot_and_settle(Some(0x08)).is_none());
        assert_eq!(rt::flush_if_dirty(), OK);
        assert_eq!(
            crate::host_io::card(|c| c.log.clone()),
            before,
            "no settings write"
        );
    }
}

#[test]
fn a_note_of_another_shape_is_removed_without_an_event() {
    let _f = Fixture::new();
    unsafe {
        *addr_of_mut!(DKRT_SET) = rt::State::INITIAL;
        rt::load();
        assert_eq!(rt::put(KEY, b"junk"), OK);
        assert!(settle_in_place(Some(0x20)).is_none());
        assert!(!key_present());
    }
}
