//! The cases the suite had before it had names: each runs the function of `contract` (or of the provider driver) that holds its code, under the lock of the service statics, and
//! leaves the statics empty for the next profile.
use crate::service_run::ServiceRun;
use dkrt_test_support::contract::{self, locked, Lifecycle};
use dkrt_test_support::rows_after_stop as stop_case;
use dkrt_test_support::{state_round_trip as state_case, Provided, Recipe};

macro_rules! as_today {
    ($($name:ident),* $(,)?) => {$(
        pub fn $name<R: Recipe>(run: &ServiceRun) {
            let _g = locked();
            contract::$name::<Provided<R>>(&run.f);
            // leave the statics empty for the next profile
            drop(Lifecycle::<Provided<R>>::new(&run.f));
        }
    )*};
}

as_today!(
    declares_its_kinds,
    validates_its_fixtures_records,
    check_writes_nothing,
    reload_equivalence,
    another_module_is_untouched,
    a_refused_commit_leaves_nothing,
    reload_ten_times,
    leaves_no_residue,
    a_refusal_during_apply_leaves_nothing,
    settle_over_the_live_set_changes_nothing,
    teardown_refusal_leaves_no_residue,
    a_reload_that_ends_leaves_no_placeholder,
    a_live_unload_and_load_keeps_the_numbers,
    a_reload_takes_over_the_parked_row_and_a_failed_one_leaves_the_gap_row,
    parked_values_belong_to_the_module_and_kit_that_left,
);

/// What one copy exports another takes and exports again as it was (a service that adopts the state part). It takes the lock itself.
pub fn state_round_trip<R: Recipe>(run: &ServiceRun) {
    state_case::<R>(&run.f);
}

/// After the stop of the service every row of every table holds the vacant value, and none points into the stopped service. It takes the lock itself.
pub fn rows_after_stop<R: Recipe>(run: &ServiceRun) {
    stop_case::<R>(&run.f);
}
