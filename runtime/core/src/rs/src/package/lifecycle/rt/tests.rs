use super::*;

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
