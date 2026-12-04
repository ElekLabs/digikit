//! A service version change against packed fixtures: the real packed header tables of the fixtures through the package graph, which decides the needs of a load, no firmware.
//! A need for a service is met by a provider of the same MINOR and a patch at least the need's (0.x); a module that needs only the runtime does not look at a service.
use super::assembly_tests::{packed, Fixture, DEVICES, DYN_MACHINE};
use super::boot_effects_assembly_tests::ENTRY_DEMO;
use dkheader::{name_hash, write_table, Pair, Table};
use dkrt_abi::package::PackageId;
use dkrt_lifecycle::{Api, LiveSet, PackageGraph, Refusal};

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

/// The table of a service file at `version`.
fn provider(service: &str, version: u32) -> Vec<u8> {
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

/// The fixture calls the machine builders: it was packed against the machines service at the version its imports name (0.8.2, `since` of `dk_machine_add`). A provider of
/// that MINOR with a patch at least 2 meets the need; another MINOR, or an older patch, does not.
#[test]
fn a_fixture_packed_against_machines_0_8_is_met_by_its_patches_and_refused_by_0_9() {
    let module = table_of(DYN_MACHINE);
    for (provider, accepted) in [
        (0x000802, true),
        (0x000805, true),
        (0x000900, false),
        (0x000801, false),
        (0x000700, false),
        (0x010000, false),
    ] {
        let got = comes_up(&module, "machines", provider);
        assert_eq!(got.is_ok(), accepted, "machines {provider:#08x}: {got:?}");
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
