//! A service version change against packed fixtures: the real packed header tables of the fixtures through the package graph, which decides the needs of a load, no firmware.
//! A need for a service is met by a provider of the same MINOR and a patch at least the need's (0.x); a module that needs only the runtime does not look at a service.
use super::assembly_tests::{packed, Fixture, DEVICES, DYN_MACHINE, FX_GAIN};
use super::service_versions::{provider, refusal_of};
use dkheader::name_hash;
use dkrt_abi::package::PackageId;
use dkrt_lifecycle::{Api, LiveSet, PackageGraph, Refusal};

const ENTRY_DEMO: Fixture = Fixture {
    leaf: "entry-demo",
    nx: "test/entry-demo",
};

/// The header table of the packed fixture `fx` (`pnpm nx:pilot run nx:pack`), as the loader reads it.
fn table_of(fx: Fixture) -> Vec<u8> {
    // the header table does not depend on the device: the first one's pack
    let file = packed(DEVICES[0], fx.leaf, "dkm", fx.nx);
    let word = |at: u32| {
        u32::from_be_bytes(file[at as usize..at as usize + 4].try_into().unwrap()) as usize
    };
    let (off, size) = (word(dkheader::H_REG_OFF), word(dkheader::H_REG_SIZE));
    file[off..off + size].to_vec()
}

/// Whether the module `file` (package 2) comes up with `service` provided at `version` (package 1), and the refusal when it does not.
fn comes_up(module: &[u8], service: &str, version: u32) -> Result<(), Refusal> {
    let provider = provider(service, version);
    let core = [Api::new(name_hash("runtime"), dkrt_sdk::RUNTIME_VERSION)];
    let g = PackageGraph::from_tables(
        &[(PackageId(1), provider.as_slice()), (PackageId(2), module)],
        &core,
    )?;
    g.bring_up_order(&[PackageId(2)], &LiveSet::of(&[]))
        .map(|_| ())
}

/// A module with declaration tables is refused by name by a service, and by a runtime, from before the tables: it would load there with nothing in it.
#[test]
fn a_module_with_tables_is_refused_by_the_service_and_the_runtime_before_them() {
    let runtime = dkrt_sdk::RUNTIME_VERSION;
    for (fixture, service, before, after) in [
        // 0.x meets a need by its own MINOR only, so each `after` is the current MINOR of the service (machines: 0.15, which removed the click calls)
        (DYN_MACHINE, "machines", 0x000D03, 0x000F00),
        (FX_GAIN, "fx", 0x000A00, 0x000B00),
    ] {
        let module = table_of(fixture);
        assert_eq!(refusal_of(&module, runtime, &[(service, after)]), None);
        let refused = |runtime, version, name| {
            assert_eq!(
                refusal_of(&module, runtime, &[(service, version)]),
                Some(Refusal::Incompatible {
                    package: PackageId(2),
                    service: name_hash(name),
                }),
                "{service}"
            );
        };
        refused(runtime, before, service);
        refused(0x001505, after, "runtime");
    }
}

/// The version of `service` that the packed `module` table needs (the surface version it was packed against).
fn need_of(module: &[u8], service: &str) -> u32 {
    let header = dkheader::PackageHeader::parse(module).unwrap();
    header
        .needs()
        .find(|n| n.service == name_hash(service))
        .map(|n| n.min_version)
        .unwrap_or_else(|| panic!("the fixture needs no {service}"))
}

/// The fixture declares a machine in tables: it was packed against the machines service at the surface version of its pack, 0.MINOR.PATCH. A provider of
/// that MINOR with a patch at least the need's meets it; an older patch, the MINOR before or after, or 1.0 does not.
#[test]
fn a_fixture_packed_against_machines_is_met_by_its_patches_and_refused_by_another_minor() {
    let module = table_of(DYN_MACHINE);
    let need = need_of(&module, "machines");
    let (minor, patch) = ((need >> 8) & 0xff, need & 0xff);
    assert!(need >> 16 == 0 && minor > 0, "a 0.x need: {need:#08x}");
    let mut cases = vec![
        (need, true),
        (need + 3, true),
        ((minor + 1) << 8, false),
        ((minor - 1) << 8 | 0x05, false),
        (0x010000, false),
    ];
    if patch > 0 {
        cases.push((need - 1, false));
    }
    for (provider, accepted) in cases {
        let got = comes_up(&module, "machines", provider);
        assert_eq!(
            got.is_ok(),
            accepted,
            "machines {provider:#08x} for a need of {need:#08x}: {got:?}"
        );
    }
}

/// `entry-demo` links only runtime imports: whatever the version of a service, it comes up (it needs none).
#[test]
fn a_fixture_that_needs_only_the_runtime_comes_up_with_any_service_version() {
    let module = table_of(ENTRY_DEMO);
    for provider in [0x000802, 0x000900, 0x010000] {
        let got = comes_up(&module, "machines", provider);
        assert!(got.is_ok(), "machines {provider:#08x}: {got:?}");
    }
}
