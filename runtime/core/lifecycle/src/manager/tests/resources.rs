use super::*;
use dkrt_fit::ledger::PoolReport;
use SeamCall::*;

fn rows(pm: &FakeManager) -> Vec<PoolReport> {
    let mut out = [PoolReport::EMPTY; 20];
    let n = pm.ledger().report(&mut out);
    out[..n].to_vec()
}

#[test]
fn a_package_that_does_not_fit_is_refused_alone_and_the_others_come_up() {
    // two users want 3 of 4 slots each: the second does not fit, the first does
    let (mut pm, probe) = world(&[
        reference(),
        user(2).wants(1, "slots", 3),
        user(3).wants(1, "slots", 3),
    ]);
    let report = pm.boot(&[id(2), id(3)]).unwrap();
    assert_eq!(brought(&report), ids(&[1, 2]));
    let [refused] = report.refused() else {
        panic!("{:?}", report.refused())
    };
    assert_eq!(refused.package, id(3));
    // its own need against what the first user left of the pool of 4
    let LifecycleError::Short { package, short } = refused.reason else {
        panic!("{:?}", refused.reason)
    };
    assert_eq!(package, id(3));
    assert_eq!((short.need(), short.free()), (3, 1));
    assert!(!probe.calls().contains(&Place(id(3))));
    assert_eq!(live(&pm, &[1, 2, 3]), [1, 2]);
    assert_eq!(rows(&pm)[0].used(), 3);
    assert!(pm.graph().node(id(2)).unwrap().is_pinned());
    assert!(!pm.graph().node(id(3)).unwrap().is_pinned());
}

#[test]
fn a_service_that_does_not_fit_is_refused_with_its_consumers_and_nothing_is_placed_for_them() {
    let (mut pm, probe) = world(&[
        reference(),
        Pkg::service(4, "big", V1).wants(1, "slots", 9),
        Pkg::module(5).needs("big", V1),
        user(2),
    ]);
    let report = pm.boot(&[id(2), id(5)]).unwrap();
    assert_eq!(brought(&report), ids(&[1, 2]));
    let refused: Vec<_> = report.refused().iter().map(|r| r.package).collect();
    assert_eq!(refused, ids(&[4, 5]));
    assert_eq!(
        report.refused()[1].reason,
        LifecycleError::NeedRefused {
            package: id(5),
            service: id(4)
        }
    );
    assert!(!probe.calls().contains(&Place(id(4))));
    assert!(!probe.calls().contains(&Place(id(5))));
}

#[test]
fn a_service_started_only_for_a_package_that_does_not_fit_is_not_placed() {
    let (mut pm, probe) = world(&[reference(), user(2).wants(1, "slots", 5)]);
    assert!(matches!(err(pm.load(id(2))), LifecycleError::Short { .. }));
    assert!(probe.calls().is_empty());
    assert!(pm.live().is_empty());
    assert!(rows(&pm).is_empty(), "the plan leaves no pool and no claim");
}

#[test]
fn a_consumer_cannot_claim_a_pool_its_service_did_not_declare() {
    let (mut pm, probe) = world(&[reference(), user(2).wants(1, "ghost", 1)]);
    let e = err(pm.load(id(2)));
    let LifecycleError::Short { package, short } = e else {
        panic!("{e:?}")
    };
    assert_eq!(package, id(2));
    assert_eq!(short.free(), 0);
    assert!(probe.calls().is_empty());
}

#[test]
fn claims_are_held_while_up_and_released_with_the_pools_after_unload() {
    let (mut pm, _) = world(&[reference(), user(2).wants(1, "slots", 3)]);
    pm.boot(&[id(1)]).unwrap();
    pm.load(id(2)).unwrap();
    assert_eq!(rows(&pm)[0].used(), 3);
    pm.unload(id(2)).unwrap();
    assert_eq!(rows(&pm)[0].used(), 0, "the consumer's claims are released");
    pm.unload(id(1)).unwrap();
    assert!(rows(&pm).is_empty(), "the service's pools are withdrawn");
}

#[test]
fn units_come_back_for_the_next_consumer() {
    let (mut pm, _) = world(&[
        reference(),
        user(2).wants(1, "slots", 3),
        user(3).wants(1, "slots", 2),
    ]);
    pm.boot(&[id(1)]).unwrap();
    pm.load(id(2)).unwrap();
    assert!(matches!(err(pm.load(id(3))), LifecycleError::Short { .. }));
    pm.unload(id(2)).unwrap();
    pm.load(id(3)).unwrap();
    assert_eq!(rows(&pm)[0].used(), 2);
}

#[test]
fn a_service_declares_its_pools_before_its_consumer_claims() {
    let (mut pm, probe) = world(&[reference(), user(2).wants(1, "slots", 1)]);
    pm.load(id(2)).unwrap();
    assert!(before(&probe.calls(), Start(id(1)), Start(id(2))));
    assert_eq!(rows(&pm)[0].used(), 1);
}

fn holder_service(pm: &FakeManager, short: dkrt_fit::ledger::PoolShort) -> Option<PackageId> {
    let _ = pm;
    short.holder().map(|o| id(o.0))
}

#[test]
fn a_hook_site_is_a_pool_of_one_and_the_second_claimant_is_short_naming_the_holder() {
    use dkheader::name_hash;
    use dkrt_fit::ledger::Owner;
    // two services take one hook site: the first holds it, the second is refused with the first named
    let (mut pm, probe) = world(&[
        Pkg::service(1, "first", V1).takes("site.x"),
        Pkg::service(2, "second", V1).takes("site.x"),
        Pkg::module(3).needs("first", V1),
        Pkg::module(4).needs("second", V1),
    ]);
    let report = pm.boot(&[id(3), id(4)]).unwrap();
    assert_eq!(brought(&report), ids(&[1, 3]));
    let refused: Vec<_> = report.refused().iter().map(|r| r.package).collect();
    assert_eq!(refused, ids(&[2, 4]));
    let LifecycleError::Short { package, short } = report.refused()[0].reason else {
        panic!("{:?}", report.refused()[0].reason)
    };
    assert_eq!(package, id(2));
    assert_eq!(
        short.pool().owner(),
        Owner::Core,
        "a site is a platform pool"
    );
    assert_eq!(short.pool().name(), name_hash("site.x"));
    assert_eq!((short.need(), short.free()), (1, 0));
    assert_eq!(
        holder_service(&pm, short),
        Some(id(1)),
        "the refusal names the holder"
    );
    assert!(!probe.calls().contains(&Place(id(2))));
}

#[test]
fn a_platform_pool_is_declared_when_first_named_and_retired_with_its_last_claim() {
    use dkheader::name_hash;
    use dkrt_fit::ledger::{Owner, PoolKey};
    let site = PoolKey::new(Owner::Core, name_hash("site.y"));
    let (mut pm, _) = world(&[
        Pkg::service(1, "svc", V1).takes("site.y"),
        Pkg::module(2).needs("svc", V1),
    ]);
    assert!(
        !pm.ledger().has(site),
        "nothing is declared before the first package is planned"
    );
    pm.boot(&[id(2)]).unwrap();
    assert!(pm.ledger().has(site));
    assert_eq!(
        rows(&pm).iter().find(|r| r.pool() == site).unwrap().used(),
        1
    );
    pm.unload(id(2)).unwrap();
    assert!(
        !pm.ledger().has(site),
        "the site goes with the service that held it"
    );
}

#[test]
fn a_shared_table_admits_services_up_to_its_capacity() {
    let (mut pm, _) = world(&[
        Pkg::service(1, "a", V1).shares("table.keys", 3, 2),
        Pkg::service(2, "b", V1).shares("table.keys", 3, 1),
        Pkg::service(3, "c", V1).shares("table.keys", 3, 1),
        Pkg::module(4).needs("a", V1).needs("b", V1),
        Pkg::module(5).needs("c", V1),
    ]);
    let report = pm.boot(&[id(4), id(5)]).unwrap();
    // a and b take 3 of 3 rows; c is short and so is the module that needs it
    assert_eq!(brought(&report), ids(&[1, 2, 4]));
    let refused: Vec<_> = report.refused().iter().map(|r| r.package).collect();
    assert_eq!(refused, ids(&[3, 5]));
    let LifecycleError::Short { short, .. } = report.refused()[0].reason else {
        panic!("{:?}", report.refused()[0].reason)
    };
    assert_eq!((short.need(), short.free()), (1, 0));
}

/// The pool of send cells in these tests: the service's `slots`, by hashes.
fn send() -> (u32, u32) {
    (dkheader::name_hash("ref"), dkheader::name_hash("slots"))
}

/// A claim of place `place` for module `n`.
fn take(pm: &mut FakeManager, n: u8, place: u8) -> Option<bool> {
    let (service, pool) = send();
    pm.claim_for(service, pool, id(n), place).map(|r| r.is_ok())
}

fn used(pm: &FakeManager) -> u32 {
    rows(pm)[0].used()
}

/// The next attach of module `n` claims place 4, a fifth send cell, for module `of`, as a service does from its attach, and fails with the ledger's status.
fn attach_past_the_limit(probe: &Probe, pm: *mut FakeManager, n: u8, of: u8) {
    // SAFETY: the manager outlives the test's calls, and the claim re-enters it from its attach as the runtime's does
    probe.during_attach(id(n), move || {
        assert_eq!(take(unsafe { &mut *pm }, of, 4), Some(false));
    });
    probe.fail(Attach(id(n)), dkrt_sdk::E_PLAN_FIT);
}

#[test]
fn an_attach_that_its_own_claim_stopped_is_a_shortage_of_that_pool() {
    let (mut pm, probe) = world(&[reference(), user(2), user(3)]);
    pm.boot(&[id(2)]).unwrap();
    for place in 0..4 {
        assert_eq!(take(&mut pm, 2, place), Some(true));
    }
    let at: *mut FakeManager = &mut pm;
    let shortage = |r: LifecycleError| {
        let LifecycleError::Short { package, short } = r else {
            panic!("not a shortage: {r:?}")
        };
        assert_eq!((package, short.pool().name()), (id(3), send().1));
    };
    let failed = |r: LifecycleError| assert!(matches!(r, LifecycleError::Failed { .. }), "{r:?}");

    attach_past_the_limit(&probe, at, 3, 3);
    shortage(err(pm.load(id(3))));
    // the refused claim was told: an attach that then fails on its own is no shortage
    probe.fail(Attach(id(3)), dkrt_sdk::E_PLAN_FIT);
    failed(err(pm.load(id(3))));
    // nor is one that another module's claim was refused in
    attach_past_the_limit(&probe, at, 3, 2);
    failed(err(pm.load(id(3))));
    // the same from a later pass of a pending attach
    probe.pending_attach(id(3), 1);
    pm.load(id(3)).unwrap();
    attach_past_the_limit(&probe, at, 3, 3);
    let report = pm.step().unwrap();
    shortage(report.refused()[0].reason);
}

#[test]
fn a_claim_at_run_time_is_the_modules_and_goes_with_its_take_down() {
    // a unit no record claims (a send cell): the service claims it for a module, which holds it whatever the service does next
    let (mut pm, _) = world(&[reference(), user(2), user(3)]);
    pm.boot(&[id(2), id(3)]).unwrap();
    assert_eq!(take(&mut pm, 2, 1), Some(true));
    assert_eq!(take(&mut pm, 2, 1), Some(true), "the same place again");
    assert_eq!(used(&pm), 1, "a place is held once");
    for (module, place) in [(2, 2), (3, 3), (3, 0)] {
        assert_eq!(take(&mut pm, module, place), Some(true));
    }
    assert_eq!(used(&pm), 4);
    assert_eq!(take(&mut pm, 3, 4), Some(false), "past the limit");

    // another route: the service gives the place back and takes it again
    let (service, pool) = send();
    assert!(pm.release_for(service, pool, id(2), 2));
    assert!(pm.release_for(service, pool, id(2), 2), "safe to repeat");
    assert_eq!(used(&pm), 3);
    assert_eq!(take(&mut pm, 2, 2), Some(true));

    pm.unload(id(2)).unwrap();
    assert_eq!(used(&pm), 2, "both places of the module went with it");
    pm.release_for(service, pool, id(2), 1);
    assert_eq!(used(&pm), 2, "never twice: the other module keeps its own");

    pm.reload(id(3)).unwrap();
    assert_eq!(used(&pm), 0, "the new copy claims for itself");
    assert_eq!(take(&mut pm, 3, 3), Some(true));
    assert_eq!(
        pm.claim_for(0xdead, pool, id(3), 1),
        None,
        "no such service"
    );
    assert_eq!(take(&mut pm, 9, 1), None, "no such module");

    pm.unload(id(3)).unwrap();
    assert!(
        rows(&pm).is_empty(),
        "the service left with its last module, and no claim stayed"
    );
}

#[test]
fn a_load_that_fails_returns_what_was_claimed_for_it() {
    let (mut pm, probe) = world(&[reference(), user(2), user(3)]);
    pm.boot(&[id(3)]).unwrap();
    probe.pending_attach(id(2), 1);
    pm.load(id(2)).unwrap();
    assert_eq!(take(&mut pm, 2, 1), Some(true));
    probe.fail(Attach(id(2)), dkrt_sdk::E_PLAN_FIT);
    pm.step();
    assert!(!live(&pm, &[2]).contains(&2));
    assert_eq!(used(&pm), 0);
}
