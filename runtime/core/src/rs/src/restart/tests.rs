//! The order of the restart's steps over a recording `Steps` and the fake platform: the busy check first and last, the note after the saves and before the settle, the reset after everything.
use super::*;
use crate::fake_platform::FakePlatform;
use dkrt_abi::profiles;
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::vec::Vec;

struct Recorder<'a> {
    p: &'a FakePlatform,
    steps: RefCell<Vec<&'static str>>,
    /// Answers of the successive `card_busy` calls (the last one repeats).
    busy: RefCell<Vec<bool>>,
    asked: Cell<usize>,
    /// `card_idle` answers true from this call on (0 is idle at once).
    idle_after: usize,
    idle_asked: Cell<usize>,
}

impl<'a> Recorder<'a> {
    fn new(p: &'a FakePlatform, busy: &[bool]) -> Self {
        Recorder {
            p,
            steps: RefCell::new(Vec::new()),
            busy: RefCell::new(busy.to_vec()),
            asked: Cell::new(0),
            idle_after: 0,
            idle_asked: Cell::new(0),
        }
    }
    fn note(&self, s: &'static str) {
        self.steps.borrow_mut().push(s);
    }
}

impl Steps for Recorder<'_> {
    unsafe fn card_busy(&self) -> bool {
        // the mask must be on at the second check: nobody can start a transfer between it and the reset
        let n = self.asked.get();
        self.asked.set(n + 1);
        self.note(if self.p.sr.get() == 7 {
            "busy?masked"
        } else {
            "busy?"
        });
        let b = self.busy.borrow();
        b[n.min(b.len() - 1)]
    }
    unsafe fn card_idle(&self) -> bool {
        let n = self.idle_asked.get();
        self.idle_asked.set(n + 1);
        self.note(if self.p.sr.get() == 7 {
            "idle?masked"
        } else {
            "idle?"
        });
        n >= self.idle_after
    }
    unsafe fn leave_note(&self, reason: u32) {
        assert_eq!(reason, 2);
        self.note("note");
    }
    unsafe fn withdraw_note(&self) {
        self.note("withdraw");
    }
    unsafe fn flush_settings(&self) {
        self.note("flush");
    }
    unsafe fn log(&self) {
        self.note("log");
    }
    unsafe fn save_working_state(&self) {
        self.note("save");
    }
}

fn run_restart(busy: &[bool]) -> (Vec<&'static str>, Result<i32, ()>, bool) {
    let p = FakePlatform::new(profiles::DT2);
    let rec = Recorder::new(&p, busy);
    let r = catch_unwind(AssertUnwindSafe(|| unsafe { run(&p, &rec, 2) }));
    let steps = rec.steps.borrow().clone();
    (steps, r.map_err(|_| ()), p.reset.get())
}

#[test]
fn the_note_goes_after_the_saves_and_the_busy_check_stays_last_before_the_reset() {
    let (steps, r, reset) = run_restart(&[false]);
    assert_eq!(
        steps,
        [
            "busy?",
            "flush",
            "log",
            "save",
            "note",
            "idle?",
            "busy?masked"
        ]
    );
    assert!(
        r.is_err() && reset,
        "the reset ran last (the fake panics where the device does not return)"
    );
}

#[test]
fn a_busy_card_refuses_before_anything_is_written() {
    let (steps, r, reset) = run_restart(&[true]);
    assert_eq!(steps, ["busy?"], "no note, no settings write");
    assert_eq!(r, Ok(E_CARD_BUSY));
    assert!(!reset);
}

#[test]
fn a_card_that_turns_busy_during_the_saves_refuses_with_the_mask_restored() {
    let (steps, r, reset) = run_restart(&[false, true]);
    assert_eq!(
        steps.last(),
        Some(&"withdraw"),
        "the refused restart takes its note back"
    );
    assert_eq!(r, Ok(E_CARD_BUSY));
    assert!(!reset);
}

#[test]
fn the_card_settles_with_the_mask_off_and_the_wait_is_bounded() {
    // a card that never goes idle: SETTLE_MS polls, every one before the mask, then the checks and the reset as always
    let p = FakePlatform::new(profiles::DT2);
    let mut rec = Recorder::new(&p, &[false]);
    rec.idle_after = usize::MAX;
    let r = catch_unwind(AssertUnwindSafe(|| unsafe { run(&p, &rec, 2) }));
    let steps = rec.steps.borrow().clone();
    assert!(r.is_err() && p.reset.get());
    assert_eq!(
        steps.iter().filter(|s| **s == "idle?").count(),
        SETTLE_MS as usize
    );
    assert!(
        !steps.contains(&"idle?masked"),
        "the wait runs with tasks, before the mask"
    );
    assert_eq!(
        steps.last(),
        Some(&"busy?masked"),
        "and the busy check stays the last step"
    );
}

#[test]
fn an_idle_card_ends_the_settle_early() {
    let p = FakePlatform::new(profiles::DT2);
    let mut rec = Recorder::new(&p, &[false]);
    rec.idle_after = 3;
    let _ = catch_unwind(AssertUnwindSafe(|| unsafe { run(&p, &rec, 2) }));
    let steps = rec.steps.borrow().clone();
    assert_eq!(
        steps.iter().filter(|s| **s == "idle?").count(),
        4,
        "three busy polls, then idle"
    );
}
