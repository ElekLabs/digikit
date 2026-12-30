use std::sync::Arc;

use super::Jobs;
use crate::control::Control;

fn entered(jobs: &Jobs, id: &str) -> Result<Arc<Control>, String> {
    let control = Arc::new(Control::new());
    jobs.enter(id, control.clone()).map(|()| control)
}

#[test]
fn a_cancel_stops_its_job_before_during_and_between_its_calls() {
    let jobs = Jobs::default();
    // before the first call
    jobs.cancel("a");
    assert!(entered(&jobs, "a").unwrap().is_cancelled());
    jobs.leave();
    // while a call runs; another job waits for it to end
    let running = entered(&jobs, "b").unwrap();
    assert!(entered(&jobs, "c").is_err());
    jobs.cancel("a");
    assert!(!running.is_cancelled());
    jobs.cancel("b");
    assert!(running.is_cancelled());
    jobs.leave();
    // the next call of the same job, and a new job at once
    assert!(entered(&jobs, "b").unwrap().is_cancelled());
    jobs.leave();
    assert!(!entered(&jobs, "c").unwrap().is_cancelled());
}
