//! Operations are safe to repeat: loading what is loaded, removing twice and stopping twice change nothing.
use crate::service_run::ServiceRun;
use dkrt_abi::provider::Provider;
use dkrt_sdk::OK;
use dkrt_test_support::contract::{expect, locked, Lifecycle};
use dkrt_test_support::FakeCore;
use dkrt_test_support::{start_boxed, Provided, Recipe};

/// The service is told again that the module `a` is up (the walker's apply of the same section, for the same record): whatever the answer, it holds what it held after the first
/// time.
pub fn loading_what_is_loaded_changes_nothing<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let f = &run.f;
    let l = Lifecycle::<Provided<R>>::new(f);
    let section = l.load_staged(0, &f.a);
    let section = section.unwrap_or_else(|e| panic!("{}: module A is refused with {e}", f.name));
    let once = l.snapshot();
    let _ = l.apply_again(0, &section);
    expect(
        "loading A twice differs from loading it once",
        f,
        &once,
        &l.snapshot(),
    );
}

/// The module `a` is removed from a record that holds nothing now: the service holds what it held after the first removal.
pub fn removing_twice_changes_nothing<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let f = &run.f;
    let l = Lifecycle::<Provided<R>>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    l.unload(0);
    let once = l.snapshot();
    l.unload(0);
    expect(
        "removing A twice differs from removing it once",
        f,
        &once,
        &l.snapshot(),
    );
}

/// A second `stop` of the owner object makes no call on the core and writes nothing.
pub fn stopping_twice_changes_nothing<R: Recipe>(run: &ServiceRun) {
    let _g = locked();
    let f = &run.f;
    let mut core = FakeCore::new();
    core.device = f.device;
    (f.image)(&mut core);
    let mut owner = core
        .as_service(|| start_boxed::<R::P>(&core))
        .unwrap_or_else(|e| panic!("{}: start refused with {e}", f.name));
    let view = |core: &FakeCore| {
        let tables: Vec<_> = core
            .tables()
            .tables()
            .report()
            .map(|t| (t.name, t.leased, t.held))
            .collect();
        (
            core.calls(),
            core.mem.borrow().clone(),
            core.settings.borrow().clone(),
            tables,
        )
    };
    <R::P as Provider<FakeCore>>::stop(&mut owner, &core);
    let once = view(&core);
    <R::P as Provider<FakeCore>>::stop(&mut owner, &core);
    assert!(
        once == view(&core),
        "{}: a second stop made a call on the core or wrote a word",
        f.name
    );
}
