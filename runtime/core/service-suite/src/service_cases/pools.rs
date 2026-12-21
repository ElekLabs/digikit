//! The pools a service owns (`[[service.resource]]`), judged the way the runtime judges them. A pool is one of three kinds, by where its capacity comes from:
//!
//! - a table pool (`limit = "table:NAME"`): the rows of a platform table. The suite fills the table and loads a module; the refusal is the one of the table.
//! - a counted pool (a number, `profile:KEY`): the resource ledger judges it when a module loads (`dkrt_fit::ledger`, the package manager's rule). The suite declares the pool with
//!   the limit of the device, claims what the example modules claim and one unit too many; and where the service claims at run time (`CoreApi::pool_claim`), it loads the modules
//!   against a pool at the size of the first claim.
//! - a pool the host cannot judge (`init`, `aggregate = "max"`, `draws_from`, no limit of its own): the suite says so by name.
//!
//! A pool that exists on the device and that no example module fills is a failure that names the pool: it would never be tested. A pool that is not on the device, or a part that
//! does not apply, is said by name with its reason (`ServiceRun::not_applicable`).
use crate::service_manifest::{Limit, Pool};
use crate::service_run::ServiceRun;
use dkrt_abi::provider::name_hash;
use dkrt_fit::ledger::{
    Aggregate, ClaimError, Owner, OwnerId, PoolKey, ResourceDecl, ResourceLedger, Want,
};
use dkrt_sdk::{E_PAGE_FULL, E_PARAM_FULL, E_PLAN_FIT, E_POOL, E_TABLE_FULL, OK};
use dkrt_test_support::contract::{expect, locked, Lifecycle, Module};
use dkrt_test_support::FakeCore;
use dkrt_test_support::{Provided, Recipe};

/// The consumer the rows that fill a table are leased to: no module record of a fixture reaches it.
const STRANGER: u8 = 60;

/// The answers that say a pool of this kind is full: a refusal under any other name (`E_FORMAT`, `E_BUSY`, `E_TYPE_USED`) does not tell the user what to free. Each code is the
/// answer of its own kind of pool only: the registry's row codes for the tables of its rows, `E_TABLE_FULL` for any table, `E_POOL` for a counted pool the service keeps itself and
/// `E_PLAN_FIT` for the ledger's.
fn full_codes(pool: &Pool) -> Vec<i32> {
    match &pool.limit {
        Limit::Table(t) => {
            let mut codes = vec![E_TABLE_FULL];
            if t.ends_with("param_rows") {
                codes.push(E_PARAM_FULL);
            }
            if t.ends_with("page_rows") {
                codes.push(E_PAGE_FULL);
            }
            codes
        }
        _ => vec![E_PLAN_FIT, E_POOL],
    }
}

/// How the suite judges one pool on one device.
enum Judged {
    /// The rows of the platform table `table` (hash `hash`).
    Table { table: String, hash: u32 },
    /// A pool of the ledger with this limit on the device; `None` for `init`, which the service gives at `start`.
    Counted { limit: Option<u32> },
}

/// The kind of `pool` on this run's device, or why the part does not apply to it.
fn judge(run: &ServiceRun, pool: &Pool) -> Result<Judged, String> {
    if let Some(parent) = &pool.draws_from {
        return Err(format!(
            "draws from `{parent}`, whose limit a host test does not model"
        ));
    }
    if pool.max {
        return Err("`aggregate = \"max\"` counts the largest claim of a consumer: a host test does not model it".into());
    }
    match &pool.limit {
        Limit::None => Err("has no limit of its own".into()),
        Limit::Init => Ok(Judged::Counted { limit: None }),
        Limit::Number(n) => Ok(Judged::Counted { limit: Some(*n) }),
        Limit::Profile(key) => {
            let hash = dkheader::name_hash(key);
            match dkrt_abi::profiles::limits(run.f.device)
                .iter()
                .find(|(k, _)| *k == hash)
            {
                None => Err(format!(
                    "not on this device: its profile has no key `{key}`"
                )),
                Some((_, n)) => Ok(Judged::Counted { limit: Some(*n) }),
            }
        }
        Limit::Table(t) => Ok(Judged::Table {
            table: t.clone(),
            hash: name_hash(t),
        }),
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

/// The units of `pool` that the records of `m` claim: the keys of each kind the module lists, times what one record of the kind claims.
fn module_claims(run: &ServiceRun, pool: &Pool, m: &Module) -> u32 {
    m.groups
        .iter()
        .map(|(kind, keys)| {
            let per: u32 = run
                .manifest
                .records()
                .iter()
                .filter(|r| r.kind == *kind)
                .flat_map(|r| r.claims.iter())
                .filter(|(p, _)| *p == pool.name)
                .map(|(_, n)| *n)
                .sum();
            per * keys.len() as u32
        })
        .sum()
}

/// The units the service holds of `pool` that it took at run time (`CoreApi::pool_claim`).
fn claimed(core: &FakeCore, pool: &Pool, service: &str) -> u32 {
    let (s, p) = (name_hash(service), name_hash(&pool.name));
    core.pool_claims
        .borrow()
        .iter()
        .filter(|c| c.0 == s && c.1 == p)
        .map(|c| c.2)
        .sum()
}

fn who(case: &str, pool: &Pool) -> String {
    format!("{case}, the pool `{}`", pool.name)
}

const REFUSES: &str = "a full pool refuses by name";
const EMPTY: &str = "every pool is empty after its modules leave";

/// With a table of the pool full, loading a module that takes rows of it is refused by a code that says the pool is full, and the service holds what it held before. A counted pool is
/// judged by the ledger as the package manager judges it at load, and by the service's own claim where it makes one.
pub fn a_full_pool_refuses_by_name_and_changes_nothing<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let pools = run.manifest.pools();
    if pools.is_empty() {
        run.not_applicable(REFUSES, "no [[service.resource]] in module.toml");
        return;
    }
    for pool in pools {
        let what = who(REFUSES, pool);
        match judge(run, pool) {
            Err(why) => run.not_applicable(&what, &why),
            Ok(Judged::Table { table, hash }) => full_table::<R>(run, pool, &table, hash, &what),
            Ok(Judged::Counted { limit }) => full_counted::<R>(run, pool, limit, &what),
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
    let codes = full_codes(pool);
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
        &l.snapshot(),
    );
}

fn full_counted<R: Recipe>(run: &ServiceRun, pool: &Pool, limit: Option<u32>, what: &str) {
    let f = &run.f;
    if limit == Some(0) {
        run.not_applicable(what, "not on this device: its limit is 0 here");
        return;
    }
    let (ua, ub) = (
        module_claims(run, pool, &f.a),
        module_claims(run, pool, &f.b),
    );
    // what the service claims at run time, when it does, with module A loaded
    let held = {
        let l = Lifecycle::<Provided<R>>::new(f);
        assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
        claimed(&l.core, pool, run.manifest.name())
    };
    assert!(
        ua + ub > 0 || held > 0,
        "{} ({}): the pool `{}` is on this device (limit {}) and no example module fills it: no record of the fixture's modules claims it, and the service made no `pool_claim` of it",
        f.name,
        run.device(),
        pool.name,
        limit.map_or("set at start".to_string(), |l| l.to_string())
    );
    if let (Some(limit), true) = (limit, ua > 0) {
        ledger_refuses_one_unit_too_many(run, pool, limit, ua, ub);
    } else if limit.is_none() {
        run.not_applicable(
            &format!("{what}, the ledger"),
            "its limit is given by the service at `start` (`init`): a host test cannot read it",
        );
    } else {
        run.not_applicable(
            &format!("{what}, the ledger"),
            "no record of module A claims it",
        );
    }
    if held > 0 {
        runtime_claim_refuses::<R>(run, pool, held, what);
    } else {
        run.not_applicable(
            &format!("{what}, the service's own claim"),
            "the service made no `pool_claim` of it when module A loaded",
        );
    }
}

/// The ledger of the package manager, with the pool as the service declares it: A fits (it must, or the module could never load), what is free fits, and one unit more is refused
/// as `E_PLAN_FIT` and changes nothing.
fn ledger_refuses_one_unit_too_many(run: &ServiceRun, pool: &Pool, limit: u32, ua: u32, ub: u32) {
    let name = format!("{} ({})", run.f.name, run.device());
    let owner = Owner::Package(OwnerId(1));
    let key = PoolKey::new(owner, name_hash(&pool.name));
    let mut ledger = ResourceLedger::new();
    ledger
        .declare(
            owner,
            &ResourceDecl::new(name_hash(&pool.name), limit, Aggregate::Sum),
        )
        .expect("the pool is declared");
    let (a, b, stranger) = (OwnerId(2), OwnerId(3), OwnerId(4));
    // a module that does not fit alone could never load: the fixture is wrong, and the ledger is right
    ledger.claim(a, &[Want::new(key, ua)]).unwrap_or_else(|e| {
        panic!(
            "{name}: module A claims {ua} of `{}` (limit {limit}) and the ledger refuses it ({e:?})",
            pool.name
        )
    });
    if ub > 0 {
        // B beside A may or may not fit: either is the ledger's own answer
        let _ = ledger.claim(b, &[Want::new(key, ub)]);
    }
    let free = limit - ledger.pool_report(key).map_or(0, |r| r.used());
    if free > 0 {
        ledger
            .claim(stranger, &[Want::new(key, free)])
            .unwrap_or_else(|e| {
                panic!(
                    "{name}: the free {free} units of `{}` are refused ({e:?})",
                    pool.name
                )
            });
    }
    let used = ledger.pool_report(key).map(|r| r.used());
    let code = match ledger.claim(stranger, &[Want::new(key, 1)]) {
        Err(ClaimError::Short(_)) => E_PLAN_FIT,
        other => panic!(
            "{name}: one unit more than the limit {limit} of the pool `{}` was not refused as short ({other:?})",
            pool.name
        ),
    };
    assert!(
        full_codes(pool).contains(&code),
        "{name}: the pool `{}` answers {code}, which does not say it is full",
        pool.name
    );
    assert_eq!(
        used,
        ledger.pool_report(key).map(|r| r.used()),
        "{name}: a refused claim changed the pool `{}`",
        pool.name
    );
}

/// The service claims units of its pool as it applies the records: with the pool as large as what A holds, loading B is refused by a code that says it is full and changes nothing.
fn runtime_claim_refuses<R: Recipe>(run: &ServiceRun, pool: &Pool, held: u32, what: &str) {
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
    if refused == OK {
        // B takes nothing of the pool: it cannot be refused by it
        l.unload(1);
        run.not_applicable(
            &format!("{what}, the service's own claim"),
            "module B claims no unit of it beyond A",
        );
        return;
    }
    let codes = full_codes(pool);
    assert!(
        codes.contains(&refused),
        "{} ({}): the pool `{}` is full, and the service's claim answered {refused}, which does not say so (one of {codes:?})",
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
        &l.snapshot(),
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
    let l = Lifecycle::<Provided<R>>::new(f);
    let mut tables = Vec::new();
    let mut counted = Vec::new();
    for pool in pools {
        let what = who(EMPTY, pool);
        match judge(run, pool) {
            Err(why) => run.not_applicable(&what, &why),
            Ok(Judged::Table { table, hash }) => match in_use(&l.core, hash) {
                None => run.not_applicable(
                    &what,
                    &format!("not on this device: the image has no table `{table}`"),
                ),
                Some(start) => tables.push((pool, table, hash, start)),
            },
            Ok(Judged::Counted { .. }) => counted.push(pool),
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
    for pool in &counted {
        if claimed(&l.core, pool, service) == 0 {
            run.not_applicable(&who(EMPTY, pool), "the service made no `pool_claim` of it");
        }
    }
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
}
