use super::{ApplyRun, ApplyStep, Busy, Jobs, Plan, BUSY_PASSES, PATH_LEN};
use crate::selection::tests::loaded;
use crate::{Pending, Selection};
use dkrt_sdk::{E_BUSY, LIVE_LOAD, LIVE_MORE, LIVE_UNLOAD, OK};
extern crate std;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

const PATHS: [&str; 3] = ["modules/a.dkm", "modules/b.dkm", "modules/c.dkm"];

/// Answers each `start` with the next of `starts` (then OK) and each `finished` with the next of `ends` (then OK).
#[derive(Default)]
struct Fake {
    calls: Vec<(u32, String)>,
    starts: Vec<i32>,
    ends: Vec<Option<i32>>,
}

impl Jobs for Fake {
    fn start(&mut self, op: u32, path: &[u8; PATH_LEN]) -> i32 {
        let len = path.iter().position(|&b| b == 0).unwrap();
        let path = String::from_utf8(path[..len].to_vec()).unwrap();
        self.calls.push((op, path));
        if self.starts.is_empty() {
            OK
        } else {
            self.starts.remove(0)
        }
    }

    fn finished(&mut self) -> Option<i32> {
        if self.ends.is_empty() {
            Some(OK)
        } else {
            self.ends.remove(0)
        }
    }
}

/// `a` is to load, `c` to unload, `b` unchanged.
fn changed() -> Selection {
    let mut s = loaded(3, |i| i > 0, |i| u8::from(i > 0));
    s.toggle(0, |_| true);
    s.toggle(2, |_| true);
    s
}

fn planned(s: &Selection) -> ApplyRun {
    let mut run = ApplyRun::new();
    assert_eq!(run.plan(s, false, |i| PATHS[i].as_bytes()), Plan::Run);
    run
}

#[test]
fn the_unloads_run_before_the_loads_and_the_last_one_ends_the_run() {
    let mut run = planned(&changed());
    let mut jobs = Fake::default();
    let steps = [
        ApplyStep::Changed,
        ApplyStep::Next,
        ApplyStep::Changed,
        ApplyStep::Done,
        ApplyStep::Idle,
    ];
    for want in steps {
        assert_eq!(run.poll(&mut jobs), want);
    }
    assert_eq!(
        jobs.calls,
        [
            // one change: the unload says that more follows, so no service leaves between the two
            (LIVE_UNLOAD | LIVE_MORE, PATHS[2].to_string()),
            (LIVE_LOAD, PATHS[0].to_string())
        ]
    );
}

#[test]
fn a_busy_slot_reads_waiting_then_the_job_loading() {
    let mut run = planned(&changed());
    let mut jobs = Fake {
        starts: vec![E_BUSY, E_BUSY],
        ends: vec![None],
        ..Fake::default()
    };
    let c = PATHS[2].as_bytes();
    assert_eq!(run.busy(c), None, "no word before the first try");
    assert_eq!(run.poll(&mut jobs), ApplyStep::Changed);
    assert_eq!(run.busy(c), Some(Busy::Waiting));
    assert_eq!(run.busy(PATHS[0].as_bytes()), None);
    assert_eq!(run.poll(&mut jobs), ApplyStep::Running);
    assert_eq!(run.poll(&mut jobs), ApplyStep::Changed);
    assert_eq!(run.busy(c), Some(Busy::Unloading));
    assert_eq!(run.poll(&mut jobs), ApplyStep::Running);
    assert_eq!(run.poll(&mut jobs), ApplyStep::Next);
    assert_eq!(run.busy(c), None);
    run.poll(&mut jobs);
    assert_eq!(run.busy(PATHS[0].as_bytes()), Some(Busy::Loading));
}

#[test]
fn a_slot_that_stays_busy_fails_after_the_limit() {
    let mut run = planned(&changed());
    let mut jobs = Fake {
        starts: vec![E_BUSY; BUSY_PASSES as usize],
        ..Fake::default()
    };
    for _ in 1..BUSY_PASSES {
        assert!(run.poll(&mut jobs) != ApplyStep::Failed(E_BUSY));
    }
    assert_eq!(run.poll(&mut jobs), ApplyStep::Failed(E_BUSY));
    assert!(!run.running());
}

#[test]
fn a_refusal_or_a_failed_job_ends_the_run_and_keeps_its_path() {
    for (starts, ends) in [(vec![-5], vec![]), (vec![], vec![Some(-5)])] {
        let mut run = planned(&changed());
        let mut jobs = Fake {
            starts,
            ends,
            ..Fake::default()
        };
        let mut step = run.poll(&mut jobs);
        if step == ApplyStep::Changed {
            step = run.poll(&mut jobs);
        }
        assert_eq!(step, ApplyStep::Failed(-5));
        assert!(!run.running());
        assert!(run.path().unwrap().starts_with(PATHS[2].as_bytes()));
        assert_eq!(jobs.calls.len(), 1, "no job after the failure");
    }
}

#[test]
fn safe_mode_restarts_and_an_unchanged_load_state_is_nothing_to_do() {
    let mut run = ApplyRun::new();
    assert_eq!(
        run.plan(&changed(), true, |i| PATHS[i].as_bytes()),
        Plan::Restart
    );
    let mut s = loaded(1, |_| true, |_| 0);
    s.toggle(0, |_| true);
    assert_eq!(
        run.plan(&s, false, |i| PATHS[i].as_bytes()),
        Plan::Nothing,
        "a saved module that is not loaded, unticked: saving is all"
    );
    assert!(!run.running());
}

#[test]
fn a_plan_while_a_run_is_on_changes_nothing() {
    let mut run = planned(&changed());
    let mut jobs = Fake::default();
    run.poll(&mut jobs);
    assert_eq!(
        run.plan(&Selection::new(), false, |i| PATHS[i].as_bytes()),
        Plan::Run
    );
    assert_eq!(run.poll(&mut jobs), ApplyStep::Next);
}

#[test]
fn every_job_not_yet_ended_names_its_change() {
    let mut run = planned(&changed());
    let (a, b, c) = (
        PATHS[0].as_bytes(),
        PATHS[1].as_bytes(),
        PATHS[2].as_bytes(),
    );
    assert_eq!(run.job_of(a), Some(Pending::Load));
    assert_eq!(run.job_of(b), None);
    assert_eq!(run.job_of(c), Some(Pending::Unload));
    let mut jobs = Fake::default();
    run.poll(&mut jobs);
    run.poll(&mut jobs);
    assert_eq!(run.job_of(c), None, "ended");
    assert_eq!(run.job_of(a), Some(Pending::Load));
    run.stop();
    assert_eq!(run.job_of(a), None);
}
