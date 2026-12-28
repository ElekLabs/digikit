use super::*;

fn wait(in_flight: bool) -> DspDown {
    DspDown::Waiting(DspWait {
        in_flight,
        rec: 3,
        idx: 1,
        code: -5,
        tries: 0,
    })
}

#[test]
fn a_live_wait_settles_and_ends_when_the_retry_completes() {
    let mut d = wait(true);
    let Retried::Settle { rec, end: Some(w) } = d.retried(true, false, 4) else {
        panic!("settles and ends")
    };
    assert_eq!((rec, w.idx, w.code), (3, 1, -5));
    assert_eq!(
        d.retried(true, false, 4),
        Retried::Ignore,
        "nothing settles twice"
    );
}

#[test]
fn a_wait_past_the_guard_is_abandoned_and_its_late_completion_still_settles_once() {
    let mut d = wait(false);
    for _ in 0..4 {
        assert_eq!(d.retried(false, true, 4), Retried::Wait);
    }
    assert!(matches!(d.retried(false, true, 4), Retried::Give(w) if w.rec == 3));
    assert_eq!(
        d.retried(false, true, 4),
        Retried::Ignore,
        "still busy: nothing more to end"
    );
    assert_eq!(
        d.retried(true, false, 4),
        Retried::Settle { rec: 3, end: None }
    );
    assert_eq!(d.retried(true, false, 4), Retried::Ignore);
}

#[test]
fn a_permanent_error_abandons_the_wait_the_same_way() {
    let mut d = wait(true);
    assert!(matches!(d.retried(false, false, 4), Retried::Give(_)));
    assert_eq!(
        d.retried(true, false, 4),
        Retried::Settle { rec: 3, end: None }
    );
}

#[test]
fn a_wait_that_starts_over_an_abandoned_one_keeps_its_record_to_settle() {
    let mut d = wait(true);
    assert!(matches!(d.retried(false, false, 4), Retried::Give(_)));
    d.wait(DspWait {
        in_flight: true,
        rec: 7,
        idx: 2,
        code: -6,
        tries: 0,
    });
    let Retried::Settle { rec, end: Some(w) } = d.retried(true, false, 4) else {
        panic!("settles and ends")
    };
    assert_eq!(
        rec, 3,
        "the abandoned record, whose take-down the manager holds"
    );
    assert_eq!(
        (w.idx, w.code),
        (2, -6),
        "the new wait still reports its own code"
    );
}

#[test]
fn a_wait_with_nothing_abandoned_keeps_its_own_record() {
    let mut d = DspDown::None;
    d.wait(DspWait {
        in_flight: false,
        rec: 7,
        idx: 2,
        code: -6,
        tries: 0,
    });
    assert!(matches!(
        d.retried(true, false, 4),
        Retried::Settle { rec: 7, .. }
    ));
}

#[test]
fn a_take_down_that_ended_elsewhere_leaves_nothing_to_settle() {
    let mut d = wait(true);
    d.retried(false, false, 4);
    d.nothing_pending();
    assert_eq!(d.retried(true, false, 4), Retried::Ignore);
}

#[test]
fn a_consumer_of_two_refused_packages_is_settled_once() {
    // two refused packages (1 and 2), each with the same taken-down list [3, 4, 1, 2]: every consumer's drop runs once over the whole step
    let taken = [PackageId(3), PackageId(4), PackageId(1), PackageId(2)];
    let mut done = RecordMask::EMPTY;
    let mut drops = [0u32; 8];
    for refused in [PackageId(1), PackageId(2)] {
        for &d in &taken {
            if d != refused && first_settle(&mut done, d) {
                drops[d.0 as usize] += 1;
            }
        }
    }
    // 1 and 2 are each skipped as the refused package of their own pass but are consumers of the other's: once each too
    assert_eq!(drops, [0, 1, 1, 1, 1, 0, 0, 0], "one drop per consumer");
    assert!((1..5).all(|r| done.contains(r)) && !done.contains(0) && !done.contains(5));
}

#[test]
fn every_module_record_is_settled_for_itself() {
    let mut done = RecordMask::EMPTY;
    for rec in 0..REC_CEIL {
        assert!(
            first_settle(&mut done, PackageId(rec as u8)),
            "record {rec}"
        );
    }
}

#[test]
fn the_graphs_refusals_are_the_planners_verdicts() {
    let p = PackageId(1);
    let graph = |r| verdict_of(&LifecycleError::Graph(r), None, 0, |_| 0, 0);
    assert_eq!(
        graph(Refusal::Unmet {
            package: p,
            service: 7
        }),
        Verdict::Refused(Reason::NeedMissing(7))
    );
    assert_eq!(
        graph(Refusal::Incompatible {
            package: p,
            service: 7
        }),
        Verdict::Refused(Reason::NeedVersion)
    );
    assert_eq!(
        graph(Refusal::Cycle { package: p }),
        Verdict::Refused(Reason::NeedMissing(0))
    );
    // a second provider of one service: `Short` of the one place of `core.services`, which the first provider holds
    assert_eq!(
        graph(Refusal::DuplicateService {
            package: p,
            service: 7
        }),
        Verdict::Refused(Reason::Short(7, dkrt_abi::plan::POOL_SERVICES))
    );
    assert_eq!(
        graph(Refusal::DuplicateService {
            package: p,
            service: 7
        })
        .result(),
        E_PLAN_FIT
    );
}
