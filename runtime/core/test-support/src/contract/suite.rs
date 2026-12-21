//! The old entry: the cases in one body, under the lock of the service statics.
use super::*;

/// The service statics are shared by the tests of one binary: the suite takes this lock.
pub(super) static SUITE: Mutex<()> = Mutex::new(());

pub(super) fn profile(f: &Fixture) -> String {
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

pub(super) fn expect(what: &str, f: &Fixture, a: &Snapshot, b: &Snapshot) {
    if a != b {
        panic!("{} ({}): {what}\n{}", f.name, profile(f), a.diff(b));
    }
}

/// The lock of the service statics: a test that loads modules through `Lifecycle` outside `contract` takes it for its length.
pub fn locked() -> MutexGuard<'static, ()> {
    SUITE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The cases of the contract (docs/plans/extension-model.md 3.5) for the subject `S` on the profile of `f`.
pub fn run<S: Subject>(f: &Fixture) {
    let _g = locked();
    declares_its_kinds::<S>(f);
    validates_its_fixtures_records::<S>(f);
    check_writes_nothing::<S>(f);
    reload_equivalence::<S>(f);
    another_module_is_untouched::<S>(f);
    a_refused_commit_leaves_nothing::<S>(f);
    reload_ten_times::<S>(f);
    leaves_no_residue::<S>(f);
    a_refusal_during_apply_leaves_nothing::<S>(f);
    settle_over_the_live_set_changes_nothing::<S>(f);
    teardown_refusal_leaves_no_residue::<S>(f);
    a_reload_that_ends_leaves_no_placeholder::<S>(f);
    a_live_unload_and_load_keeps_the_numbers::<S>(f);
    a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row::<S>(f);
    parked_values_belong_to_the_module_and_kit_that_left::<S>(f);
    // leave the statics empty for the next profile
    drop(Lifecycle::<S>::new(f));
}
