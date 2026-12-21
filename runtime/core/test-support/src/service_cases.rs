//! The cases of the shared service suite, each a function of one [`ServiceRun`] (a service on one device). The one list of their names is `__dk_cases!` below: the macro
//! `service_contract!` makes one `#[test]` for each, the lookup finds the function by name, and `NAMES` is the list for a test that counts them.
//!
//! - `as_today`: the cases that ran in the suite before it had names; their code is in `contract`.
//! - `idempotent`: loading what is loaded, removing twice and stopping twice change nothing.
//! - `pools`: a full pool refuses by name and changes nothing; every pool is empty after its modules leave.
//! - `hooks`: a hook that fires inside a call never enters the owner.
//! - `manifest`: what the row declares is what the manifest declares.
mod as_today;
mod hooks;
mod idempotent;
mod manifest;
mod pools;

pub use as_today::*;
pub use hooks::a_hook_that_fires_inside_a_call_never_enters_the_owner;
pub use idempotent::{
    loading_what_is_loaded_changes_nothing, removing_twice_changes_nothing,
    stopping_twice_changes_nothing,
};
pub use manifest::the_kinds_match_the_manifest;
pub use pools::{
    a_full_pool_refuses_by_name_and_changes_nothing, every_pool_is_empty_after_its_modules_leave,
};

use crate::provider_driver::Recipe;
use crate::service_run::ServiceRun;

/// One list of the cases, handed to the macro `$mode` with it. A case is added here and nowhere else.
#[macro_export]
#[doc(hidden)]
macro_rules! __dk_cases {
    ($mode:ident $($args:tt)*) => {
        $crate::$mode! {
            [$($args)*]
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
            state_round_trip
            rows_after_stop
            loading_what_is_loaded_changes_nothing
            removing_twice_changes_nothing
            stopping_twice_changes_nothing
            a_full_pool_refuses_by_name_and_changes_nothing
            every_pool_is_empty_after_its_modules_leave
            a_hook_that_fires_inside_a_call_never_enters_the_owner
            the_kinds_match_the_manifest
        }
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __dk_case_names {
    ([] $($case:ident)*) => { &[$(stringify!($case)),*] };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __dk_case_lookup {
    ([$name:ident, $r:ty] $($case:ident)*) => {{
        $(
            if $name == stringify!($case) {
                return Some($crate::service_cases::$case::<$r> as fn(&$crate::ServiceRun));
            }
        )*
        None
    }};
}

/// The names of the cases, in the order the suite runs them.
pub const NAMES: &[&str] = __dk_cases!(__dk_case_names);

/// The case called `name` for the recipe `R`.
pub fn case<R: Recipe>(name: &str) -> Option<fn(&ServiceRun)> {
    __dk_cases!(__dk_case_lookup name, R)
}

#[cfg(test)]
mod tests;
