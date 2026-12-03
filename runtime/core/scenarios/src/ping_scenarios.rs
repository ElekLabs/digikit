//! The `local-ping` service with its RAM table and consumers that claim its resource, through the lifecycle's steps (docs/plans/extensibility.md, section 9).
use super::*;
use dkrt_abi::core_api::CoreApi;
use dkrt_fixture_local_ping::ITEM_KIND;
use dkrt_sdk::{E_NOT_FOUND, E_PLAN_FIT};
use dkrt_test_support::Driver;

const FIRST: u32 = 10;

#[test]
fn a_consumer_that_claims_past_the_limit_is_refused_before_the_service_hears_of_it() {
    let mut w = World::new();
    assert_eq!(w.attach(0), Ok(()));
    assert_eq!(w.attach(1), Ok(()));
    assert_eq!(PINGS_LIMIT, 2);
    // R1/R3 at the host: the third claim is short; the service saw two attaches only and the table holds two rows
    assert_eq!(w.attach(2), Err(E_PLAN_FIT));
    assert_eq!(w.core.table_info(w.handle()).unwrap().leased, 2);
    assert_eq!(w.list(ALL_KINDS).len(), 2);
    // a consumer going down gives its unit back: the refused one fits now
    w.detach(0);
    assert_eq!(w.attach(2), Ok(()));
}

#[test]
fn a_module_reload_gives_its_row_back_to_the_vacant_value_and_the_new_copy_leases_again() {
    let mut w = World::new();
    w.attach(0).unwrap();
    let h = w.handle();
    assert_eq!(w.core.table_row(h, 1), FIRST as i32);
    assert!(!w.vacant(0));
    // the module goes down: its row is free at once, holding the vacant values
    w.detach(0);
    assert!(w.vacant(0));
    assert_eq!(w.core.table_row(h, 1), E_NOT_FOUND);
    assert_eq!(w.list(ITEM_KIND), []);
    // and comes up again: a row, listed with its consumer
    w.attach(0).unwrap();
    assert_eq!(w.list(ITEM_KIND), [(1, ITEM_KIND, 1)]);
}

#[test]
fn a_service_reload_vacates_every_row_it_wrote_waits_the_grace_and_the_new_copy_starts_clean() {
    let mut w = World::new();
    w.attach(0).unwrap();
    w.attach(1).unwrap();
    assert_eq!(w.list(ALL_KINDS).len(), 2);
    // closure down: the consumers go (the service's own rows are vacated at its stop), then the service
    w.detach(0);
    w.detach(1);
    // a consumer whose row is still leased when the service stops (its claim is released with the closure): the service's `remove_owner` vacates it
    w.attach(0).unwrap();
    w.ledger.release(dkrt_fit::ledger::OwnerId(0));
    let range = {
        let d = w.service.as_ref().unwrap();
        d.owner_range().unwrap()
    };
    w.stop_service();
    // nothing points into the freed service, and every row holds the vacant value
    assert_eq!(w.words_in(range.0 as u32..range.1 as u32), 0);
    assert!(w.vacant(0) && w.vacant(1));
    // the new copy: its pool is declared again, its handle is new, and the consumers come back
    w.start_service();
    w.attach(0).unwrap();
    w.attach(1).unwrap();
    assert_eq!(w.list(ALL_KINDS), [(1, ITEM_KIND, 1), (2, ITEM_KIND, 2)]);
}

#[test]
fn a_reload_refused_for_a_shortage_leaves_the_closure_up() {
    use dkrt_fit::ledger::{FitError, OwnerId, Want};
    let mut w = World::new();
    w.attach(0).unwrap();
    w.attach(1).unwrap();
    // the new copy of 0 wants both units: with its own returned it has one, and the other is 1's
    let judge = |w: &World, units| {
        w.ledger.fits_with(
            &[],
            &[OwnerId(0)],
            &[(OwnerId(0), &[Want::new(world::pings(), units)])],
        )
    };
    assert!(matches!(judge(&w, 2), Err(FitError::Short(_))));
    assert!(matches!(judge(&w, 3), Err(FitError::Short(_))));
    // the verdict took nothing down and changed no claim: both consumers are attached and the pool is as full as it was
    assert_eq!(w.core.table_info(w.handle()).unwrap().leased, 2);
    assert_eq!(w.list(ALL_KINDS).len(), 2);
    assert!(!w.vacant(0) && !w.vacant(1));
    assert_eq!(w.attach(2), Err(E_PLAN_FIT), "the pool is still full");
    // the same copy asking for what it holds fits only because its own claim is returned
    assert!(judge(&w, 1).is_ok());
}
