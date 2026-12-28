//! The scenario of the folder proof (docs/plans/extensibility.md section 7), at the lowest level that sees it (no firmware, no packed file): the service started as the runtime starts it, its pool `counts` in a resource ledger,
//! and two consumers. A consumer claims units of the pool and the service applies its records; a second consumer over the limit is refused naming the pool's shortage and holds
//! nothing; when the first goes down the service gives its items back, the claim is released and the second now fits. The kind pair carries the generic flag; the row's apply gives
//! the service the record's length without it.
use dkrt_test_support::contract::Work;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_abi::service::ApplyCtx;
use dkrt_fit::ledger::{
    Aggregate, ClaimError, Owner, OwnerId, PoolKey, ResourceDecl, ResourceLedger, Want,
};
use dkrt_svc_local_count::LocalCount;
use dkrt_sdk::records::{
    KINDS_LOCAL_COUNT, KIND_GENERIC, KIND_LOCAL_COUNT_ITEM, LEN_LOCAL_COUNT_ITEM,
};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{Driver, FakeCore, ProviderDriver, Recipe, RowBuilder, SERVICE_PACKAGE};

/// The limit of the pool `counts` in the manifest of the service.
const LIMIT: u32 = 4;

struct CountRecipe;

impl Recipe for CountRecipe {
    type P = LocalCount;
    const WORK: Work = Work::Nothing("a test service: no load or save");
    const NAME: &'static str = "local-count";
    fn parts(b: RowBuilder<LocalCount>) -> RowBuilder<LocalCount> {
        b.records(&KINDS_LOCAL_COUNT)
    }
}

type Driven = ProviderDriver<CountRecipe>;

fn counts() -> PoolKey {
    PoolKey::new(
        Owner::Package(OwnerId(SERVICE_PACKAGE.0)),
        name_hash("counts"),
    )
}

/// The service is up with its pool declared.
fn world() -> (FakeCore, Driven, ResourceLedger) {
    let core = FakeCore::new();
    let service = <Driven as Driver>::start(&core);
    let mut ledger = ResourceLedger::new();
    ledger
        .declare(
            Owner::Package(OwnerId(SERVICE_PACKAGE.0)),
            &ResourceDecl::new(name_hash("counts"), LIMIT, Aggregate::Sum),
        )
        .unwrap();
    (core, service, ledger)
}

/// A module (record `rec`) comes up with `keys`: it claims one unit for each, then the service applies the records. The claim's refusal, or the service's status.
fn up(
    (core, service, ledger): &mut (FakeCore, Driven, ResourceLedger),
    rec: u8,
    keys: &[u32],
) -> Result<(), ClaimError> {
    ledger.claim(OwnerId(rec), &[Want::new(counts(), keys.len() as u32)])?;
    let c = ApplyCtx {
        owner: rec + 1,
        reg: core::ptr::null(),
        base: 0,
        size: 0,
    };
    for k in keys {
        let status = unsafe {
            service.apply_record(core, KIND_LOCAL_COUNT_ITEM, k.to_be_bytes().as_ptr(), &c)
        };
        assert_eq!(status, 0, "the service takes the record of key {k}");
    }
    Ok(())
}

fn down((core, service, ledger): &mut (FakeCore, Driven, ResourceLedger), rec: u8) {
    unsafe { service.remove(core, rec + 1) };
    core.tables().vacate(PackageId(rec), false);
    ledger.release(OwnerId(rec));
}

fn used(ledger: &ResourceLedger) -> u32 {
    ledger.pool_report(counts()).unwrap().used()
}

#[test]
fn the_kind_pair_of_the_service_carries_the_generic_flag_and_the_record_length_without_it() {
    assert_eq!(
        KINDS_LOCAL_COUNT,
        [(KIND_LOCAL_COUNT_ITEM, LEN_LOCAL_COUNT_ITEM | KIND_GENERIC)]
    );
    let _lock = locked();
    let (core, service, _) = world();
    // the row hands the owner the body of the length less the head: four bytes, one key word
    let c = ApplyCtx {
        owner: 3,
        reg: core::ptr::null(),
        base: 0,
        size: 0,
    };
    let status = unsafe {
        service.apply_record(
            &core,
            KIND_LOCAL_COUNT_ITEM,
            7u32.to_be_bytes().as_ptr(),
            &c,
        )
    };
    assert_eq!(status, 0);
    assert_eq!(service.with_instance(|s| s.key_of(3)), Some(7));
}

#[test]
fn a_consumer_over_the_limit_is_refused_and_when_the_first_goes_down_it_fits() {
    let _lock = locked();
    let mut w = world();
    // three of four units
    up(&mut w, 1, &[11, 12, 13]).unwrap();
    assert_eq!((used(&w.2), w.1.with_instance(|s| s.held())), (3, 3));
    // two more are over the limit: refused, nothing claimed, nothing held
    assert!(matches!(
        up(&mut w, 2, &[21, 22]),
        Err(ClaimError::Short(_))
    ));
    assert_eq!((used(&w.2), w.1.with_instance(|s| s.held())), (3, 3));
    // the first goes down: the service gives its items back, the claim is released
    down(&mut w, 1);
    assert_eq!((used(&w.2), w.1.with_instance(|s| s.held())), (0, 0));
    up(&mut w, 2, &[21, 22]).unwrap();
    assert_eq!((used(&w.2), w.1.with_instance(|s| s.held())), (2, 2));
    assert_eq!(w.1.with_instance(|s| s.key_of(3)), Some(21));
}
