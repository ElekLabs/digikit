//! The folder proof over the real packed files (docs/plans/extensibility.md section 7): the service `local-count` and the modules `local-count-user` and `local-count-user-b`, each only
//! a folder, load through the package graph and the ledger without a line of the runtime that names them. The service owns a generic kind, so the runtime reads that it is generic from
//! the service's own kind pair; the pool `counts` (limit 4) is claimed by the records of the modules: the first claims three, the second two and is refused naming the pool.
//! The host runs no ColdFire code of a module (`init` is not replayed), so the claims are the ones the packed header tables carry.
use super::*;
use dkheader::{name_hash, PackageHeader};
use dkrt_fit::ledger::{Owner, OwnerId, PoolKey};

const LOCAL_COUNT: Fixture = Fixture {
    leaf: "local-count",
    nx: "core/services/local-count",
};
const USER: Fixture = Fixture {
    leaf: "local-count-user",
    nx: "test/local-count-user",
};
const USER_B: Fixture = Fixture {
    leaf: "local-count-user-b",
    nx: "test/local-count-user-b",
};

/// The units of `counts` in use, as the manager's ledger holds them; `None` while the service is not up.
fn counts_used(run: &Run, plan: &Plan) -> Option<u32> {
    let service = (0..plan.np)
        .map(|j| PackageId((PROVIDER_BASE + j) as u8))
        .find(|p| {
            run.pm
                .graph()
                .node(*p)
                .and_then(|n| n.provides())
                .is_some_and(|a| a.name() == name_hash("local-count"))
        })?;
    run.pm
        .ledger()
        .pool_report(PoolKey::new(
            Owner::Package(OwnerId(service.0)),
            name_hash("counts"),
        ))
        .map(|r| r.used())
}

#[test]
fn the_service_kind_is_generic_in_its_header_and_the_module_claims_the_pool() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let table = table_of(&service_file(*dev, LOCAL_COUNT.leaf, LOCAL_COUNT.nx));
        let kinds: Vec<_> = PackageHeader::parse(&table).unwrap().kinds().collect();
        assert_eq!(kinds.len(), 1, "{}", dev.name);
        assert_eq!(
            (kinds[0].kind, kinds[0].len),
            (
                dkheader::KIND_LOCAL_COUNT_ITEM,
                dkheader::LEN_LOCAL_COUNT_ITEM | dkheader::KIND_GENERIC
            ),
            "{}: the length word of the service's kind carries the generic flag",
            dev.name
        );
        let user = table_of(&packed(*dev, USER.leaf, "dkm", USER.nx));
        assert_eq!(
            PackageHeader::parse(&user)
                .unwrap()
                .claim_of(name_hash("local-count"), name_hash("counts")),
            3,
            "{}: three records claim three units",
            dev.name
        );
    }
}

#[test]
fn a_module_with_records_of_the_new_kind_loads_with_its_service_and_the_ledger_shows_its_claim() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let (mut l, plan) = planned(*dev, &image, &[&USER], &[LOCAL_COUNT]);
            let run = boot_run(&mut l, &plan, &[&USER], false);
            assert_eq!(run.verdict(0), Verdict::Accepted, "{}", dev.name);
            assert_eq!(counts_used(&run, &plan), Some(3), "{}", dev.name);
        }
        let _ = clean_state();
    }
}

#[test]
fn a_second_module_over_the_limit_is_refused_naming_the_pool_of_the_service() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            let (mut l, plan) = planned(*dev, &image, &[&USER, &USER_B], &[LOCAL_COUNT]);
            let run = boot_run(&mut l, &plan, &[&USER, &USER_B], false);
            assert_eq!(run.verdict(0), Verdict::Accepted, "{}", dev.name);
            assert_eq!(
                run.verdict(1),
                Verdict::Refused(Reason::Short(name_hash("local-count"), name_hash("counts"))),
                "{}: three and two units are over the limit of four",
                dev.name
            );
            assert_eq!(run.verdict(1).result(), E_PLAN_FIT, "{}", dev.name);
            assert_eq!(
                counts_used(&run, &plan),
                Some(3),
                "{}: the refused module claims nothing",
                dev.name
            );
        }
        let _ = clean_state();
    }
}
