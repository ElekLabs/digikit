//! A need for a service against the service versions of this build, through the package graph, which decides the needs of a load: tables that the builder
//! writes, no packed file. The cases over the packed fixtures are `service_versions_assembly_tests`.
use dkheader::{name_hash, write_table, Need, Pair, Table};
use dkrt_abi::package::PackageId;
use dkrt_lifecycle::{Api, LiveSet, PackageGraph, Refusal};

/// The table of a service file at `version`.
pub(super) fn provider(service: &str, version: u32) -> Vec<u8> {
    let provides = [Pair {
        a: name_hash(service),
        b: version,
    }];
    let mut out = vec![0u8; 512];
    let n = write_table(
        &Table {
            provides: &provides,
            ..Table::default()
        },
        &mut out,
    )
    .unwrap();
    out.truncate(n);
    out
}

/// The services of this build at their versions, and an older runtime than this build's when `runtime` says one: what refuses the module `file`, if anything.
pub(super) fn refusal_of(module: &[u8], runtime: u32, services: &[(&str, u32)]) -> Option<Refusal> {
    let providers: Vec<Vec<u8>> = services.iter().map(|(s, v)| provider(s, *v)).collect();
    let mut tables: Vec<(PackageId, &[u8])> = providers
        .iter()
        .enumerate()
        .map(|(i, t)| (PackageId(i as u8 + 1), t.as_slice()))
        .collect();
    let id = PackageId(tables.len() as u8 + 1);
    tables.push((id, module));
    let core = [Api::new(name_hash("runtime"), runtime)];
    let g = PackageGraph::from_tables(&tables, &core).unwrap();
    g.bring_up_order(&[id], &LiveSet::of(&[])).err()
}

/// The header table of a module that needs `service` at `version`, as one packed with the builder calls does.
fn needing(service: &str, version: u32) -> Vec<u8> {
    let needs = [Need {
        service: name_hash(service),
        min_version: version,
        hard: true,
    }];
    let mut out = vec![0u8; 512];
    let n = write_table(
        &Table {
            needs: &needs,
            ..Table::default()
        },
        &mut out,
    )
    .unwrap();
    out.truncate(n);
    out
}

/// A module of the builder calls needs the minor that had them: the services that take tables refuse it by name.
#[test]
fn a_module_of_the_builder_calls_is_refused_by_the_services_that_take_tables() {
    for (service, built_for, now) in [("machines", 0x000D03, 0x000E00), ("fx", 0x000A00, 0x000B00)]
    {
        assert_eq!(
            refusal_of(
                &needing(service, built_for),
                dkrt_sdk::RUNTIME_VERSION,
                &[(service, now)]
            ),
            Some(Refusal::Incompatible {
                package: PackageId(2),
                service: name_hash(service),
            })
        );
    }
}
