//! The order of the restart's steps over a recording `Steps` and the fake platform: the busy check first and last, the note before the settings write, the reset after everything.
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
}

impl<'a> Recorder<'a> {
    fn new(p: &'a FakePlatform, busy: &[bool]) -> Self {
        Recorder {
            p,
            steps: RefCell::new(Vec::new()),
            busy: RefCell::new(busy.to_vec()),
            asked: Cell::new(0),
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
    unsafe fn leave_note(&self, reason: u32) {
        assert_eq!(reason, 2);
        self.note("note");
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
fn the_note_goes_before_the_settings_write_and_the_busy_check_stays_last_before_the_reset() {
    let (steps, r, reset) = run_restart(&[false]);
    assert_eq!(
        steps,
        ["busy?", "note", "flush", "log", "save", "busy?masked"]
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
    assert_eq!(steps.last(), Some(&"busy?masked"));
    assert_eq!(r, Ok(E_CARD_BUSY));
    assert!(!reset);
}
