use super::*;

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
    let graph = |r| verdict_of(&LifecycleError::Graph(r), None, 0, |_| 0);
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
