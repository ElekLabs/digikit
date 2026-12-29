//! The pools a service owns (`[[service.resource]]`), judged the way the runtime judges them. A pool is one of these, by where its capacity comes from:
//!
//! - a table pool (`limit = "device:NAME"` of a table): the rows of a platform table. The suite fills the table and loads a module; the refusal is the one of the table.
//! - a counted pool (a number, `profile:KEY`, `init`): the service takes its units at run time (`CoreApi::pool_claim`), and the case runs that code. It loads module A, sees what
//!   the service holds, then sets the pool to the size of that and loads B: the load is refused by a code that says the pool is full, and nothing changes. What the package manager
//!   judges at load from the numbers of `module.toml` (`dkrt_fit::ledger`) is the tests of that crate's, not the service's: such a pool, and a pool the host cannot judge
//!   (`draws_from`, `aggregate = "max"`, no limit of its own), is written in the fixture (`ServiceFixture::pools_judged_elsewhere`) with the reason, so that a review sees it.
//!
//!   A number that the service's code keeps as well, with no `pool_claim`, is written in `ServiceFixture::pools_held_by_the_service`: the suite compares the two, and checks that
//!   the service claims no unit and that another module still gets the whole pool after one has left.
//!
//! What the suite does not run and the fixture does not say fails the case, and the message says what to add. A part that `module.toml` does not declare, or a pool that is not on
//! the device (its profile has no such key, or its limit is 0 here), is said by name with its reason (`ServiceRun::not_applicable`).
use crate::service_fixture::HeldPool;
use crate::service_manifest::{Limit, Pool};
use crate::service_run::ServiceRun;
use dkheader::name_hash;
use dkrt_abi::core_api::ResourceId;
use dkrt_sdk::{E_PAGE_FULL, E_PARAM_FULL, E_PLAN_FIT, E_POOL, E_TABLE_FULL, OK};
use dkrt_test_support::contract::{expect, locked, Lifecycle, Module};
use dkrt_test_support::FakeCore;
use dkrt_test_support::{Provided, Recipe};

/// The consumer the rows that fill a table are leased to: no module record of a fixture reaches it.
const STRANGER: u8 = 60;

/// The answers that say a pool is full: a refusal under any other name (`E_FORMAT`, `E_BUSY`, `E_TYPE_USED`) does not tell the user what to free. A table pool answers with one of the
/// registry's row codes, the set `runtime/core/sdk/src/capacity.rs` gives (`registry_rows`: `E_PAGE_FULL`, `E_PARAM_FULL`; a table of any other rows: `E_TABLE_FULL`); the suite
/// does not guess which of them by the name of the table. A counted pool answers only `E_PLAN_FIT`, which is what `pool_claim` answers when the pool's limit is spent:
/// - the runtime: `claim` in `runtime/core/src/rs/src/package/lifecycle/service_claims.rs` (`E_MISSING` when the service is not up, else `E_PLAN_FIT`);
/// - the fake core the suite runs on: `FakeCore::pool_claim` in `runtime/core/test-support/src/lib.rs`;
/// - the service that claims at run time and passes the answer to the loader: `services/fx/src/sends/send_cell.rs` (`Sends::lease` answers `E_PLAN_FIT`, "the `send_slots` pool").
///
/// `E_POOL` is not one of them: it answers for a limit that a service keeps itself with no `pool_claim` (`pools_held_by_the_service`, judged by `the_service_keeps_the_limit`, or a
/// table of its own that is no `[[service.resource]]`, as the slots of the track table of `services/samples`).
fn full_codes(pool: &Pool) -> Vec<i32> {
    match &pool.limit {
        Limit::Table(_) => vec![E_TABLE_FULL, E_PARAM_FULL, E_PAGE_FULL],
        _ => vec![E_PLAN_FIT],
    }
}

/// How the suite judges one pool on one device.
enum Judged {
    /// The rows of the platform table `table` (hash `hash`).
    Table { table: String, hash: u32 },
    /// A pool whose units the service takes at run time.
    Counted,
    /// A pool that is not on this device, and why.
    Absent(String),
    /// A pool that a host test cannot judge, and why: the fixture must list it.
    Unjudged(String),
}

/// The kind of `pool` on this run's device.
fn judge(run: &ServiceRun, pool: &Pool) -> Judged {
    if let Some(parent) = &pool.draws_from {
        return Judged::Unjudged(format!(
            "draws from `{parent}`, whose limit a host test does not model"
        ));
    }
    if pool.max {
        return Judged::Unjudged("`aggregate = \"max\"` counts the largest claim of a consumer: a host test does not model it".into());
    }
    match &pool.limit {
        Limit::None => Judged::Unjudged("has no limit of its own".into()),
        Limit::Number(0) => Judged::Absent("its limit is 0 here".into()),
        Limit::Number(_) => Judged::Counted,
        Limit::Profile(key) => {
            let hash = name_hash(key);
            match dkrt_abi::profiles::limits(run.f.device)
                .iter()
                .find(|(k, _)| *k == hash)
            {
                None => Judged::Absent(format!("its profile has no key `{key}`")),
                Some((_, 0)) => Judged::Absent(format!("its profile limit `{key}` is 0 here")),
                Some(_) => Judged::Counted,
            }
        }
        Limit::Table(t) => Judged::Table {
            table: t.clone(),
            hash: name_hash(t),
        },
    }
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

/// The units modules hold of `pool` that the service claimed for them at run time (`CoreApi::pool_claim`).
fn claimed(core: &FakeCore, pool: &Pool, service: &str) -> u32 {
    let of = ResourceId::new(name_hash(service), name_hash(&pool.name));
    core.pool_claims
        .borrow()
        .iter()
        .filter(|c| c.0 == of)
        .count() as u32
}

fn who(case: &str, pool: &Pool) -> String {
    format!("{case}, the pool `{}`", pool.name)
}

/// "name (device)": what a failure message starts with.
fn at(run: &ServiceRun) -> String {
    format!("{} ({})", run.f.name, run.device())
}

const REFUSES: &str = "a full pool refuses by name";
const EMPTY: &str = "every pool is empty after its modules leave";

/// The reason the fixture gives for `pool` being judged elsewhere (`ServiceFixture::pools_judged_elsewhere`).
fn listed(run: &ServiceRun, pool: &Pool) -> Option<&'static str> {
    run.judged_elsewhere
        .iter()
        .find(|(name, _)| *name == pool.name)
        .map(|(_, why)| *why)
}

/// An entry of the fixture's list that is not a pool of `module.toml`, or is a table pool (which the suite judges itself, so the entry says nothing true): a stale entry. An
/// entry of `full_pool_answers` that is not a table pool of `module.toml` is stale too.
fn check_listing(run: &ServiceRun) {
    for (name, _, _) in run.full_answers {
        let is_table = run
            .manifest
            .pools()
            .iter()
            .any(|p| p.name == *name && matches!(p.limit, Limit::Table(_)));
        assert!(
            is_table,
            "{}: the fixture lists the pool `{name}` in `full_pool_answers`, and module.toml has no table pool of that name: remove the entry",
            at(run)
        );
    }
    for held in &run.held {
        let is_number = run
            .manifest
            .pools()
            .iter()
            .any(|p| p.name == held.pool && matches!(p.limit, Limit::Number(_)));
        assert!(
            is_number && !run.judged_elsewhere.iter().any(|(name, _)| *name == held.pool),
            "{}: the fixture lists the pool `{}` in `pools_held_by_the_service`, and it must be a pool of module.toml with a number as its limit that is not in `pools_judged_elsewhere`",
            at(run),
            held.pool
        );
    }
    for (name, _) in run.judged_elsewhere {
        match run.manifest.pools().iter().find(|p| p.name == *name) {
            None => panic!(
                "{}: the fixture lists the pool `{name}` in `pools_judged_elsewhere`, and module.toml has no such pool: remove the entry",
                at(run)
            ),
            Some(Pool { limit: Limit::Table(_), .. }) => panic!(
                "{}: the fixture lists the pool `{name}` in `pools_judged_elsewhere`, and it is a table pool, which the suite judges itself: remove the entry",
                at(run)
            ),
            Some(_) => {}
        }
    }
}

/// The entry of the fixture's `pools_held_by_the_service` for `pool`.
fn held_by_the_service<'a>(run: &'a ServiceRun, pool: &Pool) -> Option<&'a HeldPool> {
    run.held.iter().find(|h| h.pool == pool.name)
}

/// The units of `pool` that the records of `module` claim, by the `claims` of `module.toml`.
fn claims_of(run: &ServiceRun, pool: &Pool, module: &Module) -> u32 {
    module
        .groups
        .iter()
        .map(|(kind, keys)| {
            let each: u32 = run
                .manifest
                .records()
                .iter()
                .filter(|r| r.kind == *kind)
                .flat_map(|r| &r.claims)
                .filter(|(name, _)| *name == pool.name)
                .map(|(_, units)| *units)
                .sum();
            each * keys.len() as u32
        })
        .sum()
}

/// A pool that a host test cannot judge: the fixture says so with a reason, or the case fails and names what to add.
fn unjudged(run: &ServiceRun, pool: &Pool, why: &str, what: &str) {
    match listed(run, pool) {
        Some(reason) => run.not_applicable(what, &format!("judged elsewhere, the fixture says: {reason} ({why})")),
        None => panic!(
            "{}: the pool `{}` {why}, so the suite does not run it: list it in `pools_judged_elsewhere` of the fixture with the reason",
            at(run),
            pool.name
        ),
    }
}

/// Whether the case judges the counted `pool` by the service's own claims. It does when the service holds units of it (`held`, with modules A and B loaded). When it holds none,
/// no service code runs against the pool: the fixture must say that only the package manager judges it (`pools_judged_elsewhere`), or the case fails. A listed pool that the
/// service does claim is a failure too: the entry is stale.
fn claims_at_run_time(run: &ServiceRun, pool: &Pool, held: u32, what: &str) -> bool {
    match (listed(run, pool), held > 0) {
        (Some(reason), false) => {
            run.not_applicable(what, &format!("judged elsewhere, the fixture says: {reason}"));
            false
        }
        (Some(_), true) => panic!(
            "{}: the fixture lists the pool `{}` in `pools_judged_elsewhere`, and the service claims {held} unit(s) of it at run time (`pool_claim`): remove the entry",
            at(run),
            pool.name
        ),
        (None, false) => panic!(
            "{}: the pool `{}` is on this device and the service never claims it (`pool_claim`) while modules A and B load, so no service code is run against it: if the service keeps the limit itself, list it in `pools_held_by_the_service` of the fixture; if only the package manager judges it at load, list it in `pools_judged_elsewhere` with that reason",
            at(run),
            pool.name
        ),
        (None, true) => true,
    }
}

/// With a table of the pool full, loading a module that takes rows of it is refused by a code that says the pool is full, and the service holds what it held before. A counted pool
/// is judged by the service's own claim: the pool is as large as what module A holds, and loading B is refused.
pub fn a_full_pool_refuses_by_name_and_changes_nothing<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let pools = run.manifest.pools();
    if pools.is_empty() {
        run.not_applicable(REFUSES, "no [[service.resource]] in module.toml");
        return;
    }
    check_listing(run);
    for pool in pools {
        let what = who(REFUSES, pool);
        match judge(run, pool) {
            Judged::Absent(why) => run.not_applicable(&what, &format!("not on this device: {why}")),
            Judged::Unjudged(why) => unjudged(run, pool, &why, &what),
            Judged::Table { table, hash } => full_table::<R>(run, pool, &table, hash, &what),
            Judged::Counted => match held_by_the_service(run, pool) {
                Some(held) => the_service_keeps_the_limit::<R>(run, pool, held),
                None => full_counted::<R>(run, pool, &what),
            },
        }
    }
}

fn full_table<R: Recipe>(run: &ServiceRun, pool: &Pool, table: &str, hash: u32, what: &str) {
    let f = &run.f;
    let l = Lifecycle::<Provided<R>>::new(f);
    // a table this device's image does not have (the page rows of a device with no pages): the pool is not on this device
    let Some(start) = in_use(&l.core, hash) else {
        run.not_applicable(
            what,
            &format!("not on this device: the image has no table `{table}`"),
        );
        return;
    };
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    let takes = in_use(&l.core, hash) != Some(start);
    l.unload(0);
    drop(l);
    assert!(
        takes,
        "{} ({}): the pool `{}` ({table}) is on this device and no example module takes rows of it: give a module of the fixture a record that does",
        f.name,
        run.device(),
        pool.name
    );
    let l = Lifecycle::<Provided<R>>::new(f);
    fill(&l.core, hash);
    let before = l.snapshot();
    let refused = l.load(0, &f.a);
    let mut codes = full_codes(pool);
    // a service that answers a full table in another name says so, with its reason (`ServiceFixture::full_pool_answers`)
    codes.extend(
        run.full_answers
            .iter()
            .filter(|(name, _, _)| *name == pool.name)
            .map(|(_, code, _)| *code),
    );
    assert!(
        codes.contains(&refused),
        "{} ({}): the pool `{}` ({table}) is full, and the load answered {refused}, which does not say so (one of {codes:?})",
        f.name,
        run.device(),
        pool.name
    );
    expect(
        &format!(
            "a refusal by the full pool `{}` changed the service",
            pool.name
        ),
        f,
        &before,
        // a value the service leaves in a free row after a release is the same after a refusal (`kept`, `rows.kept`)
        &l.snapshot()
            .without_kept(&before, &|a, v| (f.kept)(&l.core, a, v), &|i, v| {
                (f.rows.kept)(&l.core, i, v)
            }),
    );
}

fn full_counted<R: Recipe>(run: &ServiceRun, pool: &Pool, what: &str) {
    let f = &run.f;
    // what the service holds of the pool with module A loaded, and with B beside it
    let (with_a, with_both) = {
        let l = Lifecycle::<Provided<R>>::new(f);
        assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
        let with_a = claimed(&l.core, pool, run.manifest.name());
        assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
        (with_a, claimed(&l.core, pool, run.manifest.name()))
    };
    if claims_at_run_time(run, pool, with_both, what) {
        runtime_claim_refuses::<R>(run, pool, with_a);
    }
}

/// The service's code keeps the number of the pool: it takes a module that claims what `module.toml` declares and refuses one that claims more.
fn the_service_keeps_the_limit<R: Recipe>(run: &ServiceRun, pool: &Pool, held: &HeldPool) {
    let f = &run.f;
    let Limit::Number(limit) = pool.limit else {
        unreachable!("check_listing: the limit of a held pool is a number")
    };
    let name = format!("{}: the pool `{}`", at(run), pool.name);
    let (full, over) = (
        claims_of(run, pool, &held.full),
        claims_of(run, pool, &held.over),
    );
    // one more than the limit: with a larger `over`, a code that keeps a number in between would pass
    assert!(
        full == limit && over == limit + 1,
        "{name}: module.toml declares {limit}, and the fixture's modules claim {full} (`full`) and {over} (`over`): `full` claims the limit and `over` one unit more, as the limit in module.toml and the one in the code must agree"
    );
    let l = Lifecycle::<Provided<R>>::new(f);
    let taken = l.load(0, &held.full);
    assert_eq!(
        taken, OK,
        "{name}: module.toml declares {limit}, and the service refuses a module that claims {limit} ({taken}): the code keeps a smaller number"
    );
    let units = claimed(&l.core, pool, run.manifest.name());
    assert_eq!(
        units, 0,
        "{name}: the fixture lists it in `pools_held_by_the_service`, and the service claims {units} unit(s) of it at run time (`pool_claim`): remove the entry"
    );
    l.unload(0);
    let before = l.snapshot();
    let refused = l.load(0, &held.over);
    assert!(
        [E_POOL, E_PLAN_FIT].contains(&refused),
        "{name}: module.toml declares {limit}, and a module that claims {over} was answered {refused}, not refused as too many: the code keeps a larger number"
    );
    expect(
        &format!(
            "a refusal by the full pool `{}` changed the service",
            pool.name
        ),
        f,
        &before,
        &l.snapshot()
            .without_kept(&before, &|a, v| (f.kept)(&l.core, a, v), &|i, v| {
                (f.rows.kept)(&l.core, i, v)
            }),
    );
}

/// A pool the service keeps itself has no claim to count: it is empty when, after `full` has left, `again` (other keys, another place) gets the whole pool. With the same keys in the
/// same place, a unit left behind would be accepted as held already.
fn the_kept_limit_is_free_again<R: Recipe>(run: &ServiceRun, pool: &Pool, held: &HeldPool) {
    let name = format!("{}: the pool `{}`", at(run), pool.name);
    let keys = |m: &Module| -> Vec<(u32, u32)> {
        m.groups
            .iter()
            .flat_map(|(kind, keys)| keys.iter().map(|k| (*kind, *k)))
            .collect()
    };
    let first = keys(&held.full);
    assert!(
        claims_of(run, pool, &held.again) == claims_of(run, pool, &held.full)
            && held.again.sel != held.full.sel
            && keys(&held.again).iter().all(|k| !first.contains(k)),
        "{name}: `again` of the fixture must claim what `full` claims, with other keys and another `sel`: else units that stay behind are not seen"
    );
    let l = Lifecycle::<Provided<R>>::new(&run.f);
    assert_eq!(l.load(0, &held.full), OK, "{name}: `full` is refused");
    l.unload(0);
    assert_eq!(
        l.load(1, &held.again),
        OK,
        "{name} holds units after its modules left: `again` is refused"
    );
}

/// The service claims units of its pool as it applies the records: with the pool as large as what A holds, loading B is refused by a code that says it is full and changes nothing.
fn runtime_claim_refuses<R: Recipe>(run: &ServiceRun, pool: &Pool, held: u32) {
    let f = &run.f;
    let l = Lifecycle::<Provided<R>>::new(f);
    l.core.pool_limit.set(Some(held));
    assert_eq!(
        l.load(0, &f.a),
        OK,
        "{}: module A is refused by a pool of {held}",
        f.name
    );
    let before = l.snapshot();
    let refused = l.load(1, &f.b);
    assert_ne!(
        refused,
        OK,
        "{}: module B was loaded into the pool `{}` of {held}, which A fills: B claims no unit beyond A, so the full pool is never seen; give module B a record that claims",
        at(run),
        pool.name
    );
    let codes = full_codes(pool);
    assert!(
        codes.contains(&refused),
        "{}: the pool `{}` is full, and the service's claim answered {refused}, which does not say so (one of {codes:?})",
        at(run),
        pool.name
    );
    expect(
        &format!(
            "a refusal by the full pool `{}` changed the service",
            pool.name
        ),
        f,
        &before,
        // a value the service leaves in a free row after a release is the same after a refusal (`kept`, `rows.kept`)
        &l.snapshot()
            .without_kept(&before, &|a, v| (f.kept)(&l.core, a, v), &|i, v| {
                (f.rows.kept)(&l.core, i, v)
            }),
    );
}

/// After the modules of the fixture have left, no row of any table pool is in use that was not at the start, and the service holds no unit of a pool it claimed.
pub fn every_pool_is_empty_after_its_modules_leave<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let f = &run.f;
    let pools = run.manifest.pools();
    if pools.is_empty() {
        run.not_applicable(EMPTY, "no [[service.resource]] in module.toml");
        return;
    }
    check_listing(run);
    let l = Lifecycle::<Provided<R>>::new(f);
    let mut tables = Vec::new();
    let mut counted = Vec::new();
    let mut kept = Vec::new();
    for pool in pools {
        let what = who(EMPTY, pool);
        match judge(run, pool) {
            Judged::Absent(why) => run.not_applicable(&what, &format!("not on this device: {why}")),
            Judged::Unjudged(why) => unjudged(run, pool, &why, &what),
            Judged::Table { table, hash } => match in_use(&l.core, hash) {
                None => run.not_applicable(
                    &what,
                    &format!("not on this device: the image has no table `{table}`"),
                ),
                Some(start) => tables.push((pool, table, hash, start)),
            },
            Judged::Counted => match held_by_the_service(run, pool) {
                Some(held) => kept.push((pool, held)),
                None => counted.push(pool),
            },
        }
    }
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
    for (pool, table, hash, start) in &tables {
        assert!(
            in_use(&l.core, *hash) != Some(*start),
            "{} ({}): the pool `{}` ({table}) is on this device and no example module takes rows of it",
            f.name,
            run.device(),
            pool.name
        );
    }
    let service = run.manifest.name();
    let counted: Vec<_> = counted
        .into_iter()
        .filter(|pool| {
            claims_at_run_time(
                run,
                pool,
                claimed(&l.core, pool, service),
                &who(EMPTY, pool),
            )
        })
        .collect();
    l.unload(0);
    l.unload(1);
    for (pool, table, hash, start) in tables {
        assert_eq!(
            in_use(&l.core, hash),
            Some(start),
            "{} ({}): the pool `{}` ({table}) holds rows after its modules left",
            f.name,
            run.device(),
            pool.name
        );
    }
    for pool in counted {
        assert_eq!(
            claimed(&l.core, pool, service),
            0,
            "{} ({}): the service still holds units of the pool `{}` after its modules left",
            f.name,
            run.device(),
            pool.name
        );
    }
    // a lifecycle of its own for each, so only after the one above is gone
    drop(l);
    for (pool, held) in kept {
        the_kept_limit_is_free_again::<R>(run, pool, held);
    }
}
