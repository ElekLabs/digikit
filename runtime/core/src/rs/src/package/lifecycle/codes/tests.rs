use super::*;
use dkrt_abi::package::PackageId;
use dkrt_lifecycle::State;

const P: PackageId = PackageId(1);

#[test]
fn a_failed_rebuild_of_the_graph_is_reported_over_the_verdict() {
    let bad = LifecycleError::Graph(Refusal::BadTable { package: P });
    assert_eq!(after_restore(OK, Ok(())), OK);
    assert_eq!(after_restore(E_PLAN_FIT, Ok(())), E_PLAN_FIT);
    assert_eq!(after_restore(OK, Err(bad)), E_FORMAT);
    assert_eq!(after_restore(E_PLAN_FIT, Err(bad)), E_FORMAT);
}

#[test]
fn a_failed_step_keeps_the_loaders_code_and_the_other_causes_get_the_planners_codes() {
    let failed = LifecycleError::Failed {
        package: P,
        entering: State::Started,
        status: E_INIT,
    };
    assert_eq!(code_of(&failed), E_INIT);
    assert_eq!(
        code_of(&LifecycleError::NeedRefused {
            package: P,
            service: PackageId(9)
        }),
        E_MISSING
    );
    assert_eq!(
        code_of(&LifecycleError::Admission {
            package: P,
            status: E_PLAN_KEY
        }),
        E_PLAN_KEY
    );
    assert_eq!(
        code_of(&LifecycleError::Graph(Refusal::Unmet {
            package: P,
            service: 7
        })),
        E_MISSING
    );
    assert_eq!(
        code_of(&LifecycleError::Graph(Refusal::Incompatible {
            package: P,
            service: 7
        })),
        E_CONTRACT
    );
    assert_eq!(
        code_of(&LifecycleError::Graph(Refusal::Cycle { package: P })),
        E_MISSING
    );
    assert_eq!(
        code_of(&LifecycleError::Graph(Refusal::DuplicateService {
            package: P,
            service: 7
        })),
        E_PLAN_OWNER
    );
    assert_eq!(
        code_of(&LifecycleError::Declaration { package: P }),
        E_DECL_KIND
    );
    assert_eq!(
        code_of(&LifecycleError::Install {
            package: P,
            error: InstallError::Backend(E_IMPORT)
        }),
        E_IMPORT
    );
    assert_eq!(
        code_of(&LifecycleError::Install {
            package: P,
            error: InstallError::TableFull
        }),
        E_PLAN_FIT
    );
    assert_eq!(
        code_of(&LifecycleError::CannotStop {
            package: P,
            status: E_RELOAD_ROUTED
        }),
        E_RELOAD_ROUTED
    );
    assert_eq!(
        code_of(&LifecycleError::Busy {
            package: P,
            task: None
        }),
        E_BUSY
    );
}
