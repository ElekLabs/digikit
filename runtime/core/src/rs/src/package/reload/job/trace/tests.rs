use super::*;

#[test]
fn a_step_ends_only_when_its_begin_was_logged() {
    let mut t = JobTrace::new();
    // the sink is off during the check: nothing is logged, nothing is open
    assert_eq!(t.plan(false, step::CHECK, false), Plan::NONE);
    // it attaches during the quiesce: that step begins, and the check has no end
    let p = t.plan(true, step::QUIESCE, false);
    assert_eq!((p.end, p.begin), (None, Some(Step::JobQuiesce)));
    let p = t.plan(true, step::UNLOAD, false);
    assert_eq!(
        (p.end, p.begin),
        (Some(Step::JobQuiesce), Some(Step::JobUnload))
    );
    // the same step again: no event
    assert_eq!(t.plan(true, step::UNLOAD, false), Plan::NONE);
    let p = t.plan(true, step::DONE, true);
    assert_eq!(
        (p.end, p.begin, p.note),
        (Some(Step::JobUnload), None, true)
    );
}

#[test]
fn a_sink_that_attaches_before_the_end_of_the_job_gets_no_end() {
    let mut t = JobTrace::new();
    t.plan(false, step::UNLOAD, false);
    let p = t.plan(true, step::DONE, true);
    assert_eq!((p.end, p.begin, p.note), (None, None, true));
}
