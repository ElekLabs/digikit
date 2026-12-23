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

/// The one list of the contract's cases (docs/plans/extension-model.md 3.5), by name. `__dk_contract_cases!(path::to::macro, prefix tokens)` calls that macro with the prefix, a `;` and
/// the names; `cases` and the service suite's `#[test]` functions are made from it, so a case is in both or in neither.
#[macro_export]
#[doc(hidden)]
macro_rules! __dk_contract_cases {
    (@vec $s:ty ; $($n:ident)*) => {
        ::std::vec![$((stringify!($n), $crate::contract::$n::<$s> as fn(&$crate::contract::Fixture))),*]
    };
    ($($cb:ident)::+, $($pre:tt)*) => {
        $($cb)::+! { $($pre)* ;
            declares_its_kinds
            validates_its_fixtures_records
            check_writes_nothing
            reload_equivalence
            another_module_is_untouched
            a_refused_commit_leaves_nothing
            reload_ten_times
            leaves_no_residue
            a_refusal_during_apply_leaves_nothing
            settle_over_the_live_set_changes_nothing
            teardown_refusal_leaves_no_residue
            a_reload_that_ends_leaves_no_placeholder
            a_live_unload_and_load_keeps_the_numbers
            a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row
            parked_values_belong_to_the_module_and_kit_that_left
        }
    };
}

/// A case of the contract with its name.
pub type NamedCase = (&'static str, fn(&Fixture));

/// The cases of the contract for the subject `S`, each with its name: run by [`run`] and by the shared suite.
pub fn cases<S: Subject>() -> Vec<NamedCase> {
    crate::__dk_contract_cases!(crate::__dk_contract_cases, @vec S)
}

/// The cases of the contract for the subject `S` on the profile of `f`.
pub fn run<S: Subject>(f: &Fixture) {
    let _g = locked();
    run_cases::<S>(f);
}

/// The cases of `run`, for a caller that holds the suite lock already (`provider_contract` runs more cases than these under one lock).
pub(crate) fn run_cases<S: Subject>(f: &Fixture) {
    for (_, case) in cases::<S>() {
        case(f);
    }
    // leave the statics empty for the next profile
    drop(Lifecycle::<S>::new(f));
}
