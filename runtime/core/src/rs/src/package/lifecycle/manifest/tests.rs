use super::*;
use crate::package::lifecycle::code_of;
use crate::package::loader::discover::is_runtime_service;
use crate::test_lock::LOCK;
use dkheader::{name_hash, write_table, Need, Table};
use dkrt_lifecycle::{LifecycleError, LiveSet, PackageGraph};
use dkrt_sdk::{E_CONTRACT, E_MISSING};
use std::vec;
use std::vec::Vec;

fn needing(service: &str, min_version: u32, hard: bool) -> Vec<u8> {
    let needs = [Need {
        service: name_hash(service),
        min_version,
        hard,
    }];
    let mut b = vec![0u8; 64];
    let n = write_table(
        &Table {
            needs: &needs,
            ..Table::default()
        },
        &mut b,
    )
    .unwrap();
    b.truncate(n);
    b
}

/// The code of the refusal of a module that has the one need, in a graph of the core's APIs and nothing else (`None`: it comes up).
fn refused_with(
    core: &PlatformSet,
    service: &str,
    min_version: u32,
    hard: bool,
) -> Option<i32> {
    let table = needing(service, min_version, hard);
    let g =
        PackageGraph::from_tables(&[(PackageId(0), table.as_slice())], core.apis()).unwrap();
    g.bring_up_order(&[PackageId(0)], &LiveSet::new())
        .err()
        .map(|e| code_of(&LifecycleError::Graph(e)))
}

#[test]
fn a_service_file_or_a_loaded_row_is_never_the_cores_and_the_runtime_floor_follows_the_old_rule(
) {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    // `machines` is a loaded row in the host tests, as it is a `.dks` on the device
    crate::package::provider_rows::test_machines();
    let core = PlatformSet::runtime();
    let has = |n: &str| core.apis().iter().any(|a| a.name() == name_hash(n));
    assert!(has("runtime") && has("ui"));
    // `fx` has handle types in the SDK, but a `.dks` provides it: a need of it needs the provider, whatever the table of the runtime holds
    assert!(!has("fx"));
    assert_eq!(refused_with(&core, "fx", 0, true), Some(E_MISSING));
    // a loaded service row is no API of the core: a need of it is not met without its provider
    let rows = crate::package::handlers::services();
    assert!(rows
        .rows
        .iter()
        .any(|r| r.name() == dkheader::name_hash("machines")));
    assert!(!has("machines"));
    assert_eq!(refused_with(&core, "machines", 0, true), Some(E_MISSING));
    // the one rule of the core's names: the boot's search and the admission ask `is_runtime_service`, the graph asks these APIs
    for name in ["runtime", "ui", "fx", "machines", "nothing-like-it"] {
        assert_eq!(is_runtime_service(name_hash(name)), has(name), "{name}");
    }
    // the floor: a need of 0 or of an older runtime is met, a newer one refuses the module (`E_CONTRACT`) when hard and nothing when soft
    let v = dkrt_sdk::RUNTIME_VERSION;
    assert_eq!(refused_with(&core, "runtime", 0, true), None);
    assert_eq!(refused_with(&core, "runtime", v, true), None);
    assert_eq!(
        refused_with(&core, "runtime", v + 1, true),
        Some(E_CONTRACT)
    );
    assert_eq!(refused_with(&core, "runtime", v + 1, false), None);
}
