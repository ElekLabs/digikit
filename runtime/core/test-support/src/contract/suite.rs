//! The old entry: the cases in one body, under the lock of the service statics.
use super::*;

/// The service statics are shared by the tests of one binary: the suite takes this lock.
pub(super) static SUITE: Mutex<()> = Mutex::new(());

pub fn profile(f: &Fixture) -> String {
    dkrt_abi::profiles::ALL
        .iter()
        .find(|p| p.id == f.device)
        .map(|p| {
            String::from_utf8_lossy(&p.name.to_be_bytes())
                .trim_end_matches('\0')
                .to_string()
        })
        .unwrap_or_else(|| format!("device {}", f.device))
}

pub fn expect(what: &str, f: &Fixture, a: &Snapshot, b: &Snapshot) {
    if a != b {
        panic!("{} ({}): {what}\n{}", f.name, profile(f), a.diff(b));
    }
}

/// The lock of the service statics: a test that loads modules through `Lifecycle` outside `contract` takes it for its length.
pub fn locked() -> MutexGuard<'static, ()> {
    SUITE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The cases of the contract (docs/plans/extension-model.md 3.5) for the subject `S`, each with its name: the one list, run by [`run`] and by the shared suite.
pub fn cases<S: Subject>() -> [(&'static str, fn(&Fixture)); 15] {
    [
        ("declares_its_kinds", declares_its_kinds::<S>),
        (
            "validates_its_fixtures_records",
            validates_its_fixtures_records::<S>,
        ),
        ("check_writes_nothing", check_writes_nothing::<S>),
        ("reload_equivalence", reload_equivalence::<S>),
        (
            "another_module_is_untouched",
            another_module_is_untouched::<S>,
        ),
        (
            "a_refused_commit_leaves_nothing",
            a_refused_commit_leaves_nothing::<S>,
        ),
        ("reload_ten_times", reload_ten_times::<S>),
        ("leaves_no_residue", leaves_no_residue::<S>),
        (
            "a_refusal_during_apply_leaves_nothing",
            a_refusal_during_apply_leaves_nothing::<S>,
        ),
        (
            "settle_over_the_live_set_changes_nothing",
            settle_over_the_live_set_changes_nothing::<S>,
        ),
        (
            "teardown_refusal_leaves_no_residue",
            teardown_refusal_leaves_no_residue::<S>,
        ),
        (
            "a_reload_that_ends_leaves_no_placeholder",
            a_reload_that_ends_leaves_no_placeholder::<S>,
        ),
        (
            "a_live_unload_and_load_keeps_the_numbers",
            a_live_unload_and_load_keeps_the_numbers::<S>,
        ),
        (
            "a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row",
            a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row::<S>,
        ),
        (
            "parked_values_belong_to_the_module_and_kit_that_left",
            parked_values_belong_to_the_module_and_kit_that_left::<S>,
        ),
    ]
}

/// The cases of the contract for the subject `S` on the profile of `f`.
pub fn run<S: Subject>(f: &Fixture) {
    let _g = locked();
    for (_, case) in cases::<S>() {
        case(f);
    }
    // leave the statics empty for the next profile
    drop(Lifecycle::<S>::new(f));
}
