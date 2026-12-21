//! The pools a service owns (`[[service.resource]]`). A host test sees the pools whose capacity is a platform table (`limit = "table:NAME"`) as the rows of that table in use.
use crate::service_run::ServiceRun;
use dkrt_abi::provider::name_hash;
use dkrt_sdk::{E_PAGE_FULL, E_PARAM_FULL, E_POOL, E_TABLE_FULL, OK};
use dkrt_test_support::contract::{expect, locked, Lifecycle};
use dkrt_test_support::FakeCore;
use dkrt_test_support::{Provided, Recipe};

/// The consumer the rows that fill a table are leased to: no module record of a fixture reaches it.
const STRANGER: u8 = 60;

/// The answers that say a pool is full: a refusal under any other name (`E_FORMAT`, `E_BUSY`, `E_TYPE_USED`) does not tell the user what to free.
const FULL: [i32; 4] = [E_TABLE_FULL, E_POOL, E_PARAM_FULL, E_PAGE_FULL];

/// The platform tables the manifest's pools are, as (pool, table name, table hash).
fn table_pools(run: &ServiceRun) -> Vec<(String, String, u32)> {
    run.manifest
        .pools()
        .iter()
        .filter_map(|p| {
            p.table
                .as_ref()
                .map(|t| (p.name.clone(), t.clone(), name_hash(t)))
        })
        .collect()
}

/// The rows of the table in use (leased or held), `None` when the image has no such table.
fn in_use(core: &FakeCore, table: u32) -> Option<u16> {
    core.tables()
        .tables()
        .report()
        .find(|t| t.name == table)
        .map(|t| t.leased + t.held)
}

/// Lease every free row of `table` to a stranger.
fn fill(core: &FakeCore, table: u32) {
    let mut t = core.tables();
    t.begin_start(dkrt_abi::package::PackageId(STRANGER));
    let h = t
        .open(table)
        .expect("the table of the pool is in the image");
    let row = vec![0u8; t.tables().table(table).expect("bound").desc().row_bytes()];
    let mut key = 0xf000_0000u32;
    while t.add(h, STRANGER, key, &row).is_ok() {
        key += 1;
    }
    t.end_start();
}

/// With a table of the pool full, loading a module that takes rows of it is refused by a code that says the pool is full, and the service holds what it held before.
pub fn a_full_pool_refuses_by_name_and_changes_nothing<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let f = &run.f;
    for (pool, table, hash) in table_pools(run) {
        let l = Lifecycle::<Provided<R>>::new(f);
        // a table this device's image does not have (the page rows of a device with no pages): the pool is not on this device
        let Some(start) = in_use(&l.core, hash) else {
            continue;
        };
        assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
        let takes = in_use(&l.core, hash) != Some(start);
        l.unload(0);
        drop(l);
        if !takes {
            continue; // no module of the fixture takes rows of this pool
        }
        let l = Lifecycle::<Provided<R>>::new(f);
        fill(&l.core, hash);
        let before = l.snapshot();
        let refused = l.load(0, &f.a);
        assert!(
            FULL.contains(&refused),
            "{}: the pool `{pool}` ({table}) is full, and the load answered {refused}, which does not say so (one of {FULL:?})",
            f.name
        );
        expect(
            &format!("a refusal by the full pool `{pool}` changed the service"),
            f,
            &before,
            &l.snapshot(),
        );
    }
}

/// After the modules of the fixture have left, no row of any table pool is in use that was not at the start.
pub fn every_pool_is_empty_after_its_modules_leave<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let f = &run.f;
    let pools = table_pools(run);
    let l = Lifecycle::<Provided<R>>::new(f);
    // a table this device's image does not have is not a pool of this device
    let pools: Vec<_> = pools
        .into_iter()
        .filter(|(_, _, hash)| in_use(&l.core, *hash).is_some())
        .collect();
    let start: Vec<u16> = pools
        .iter()
        .map(|(_, _, hash)| in_use(&l.core, *hash).unwrap_or(0))
        .collect();
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
    l.unload(0);
    l.unload(1);
    for ((pool, _, hash), was) in pools.iter().zip(start) {
        let now = in_use(&l.core, *hash);
        assert_eq!(
            now,
            Some(was),
            "{}: the pool `{pool}` holds rows after its modules left",
            f.name
        );
    }
}
