//! The cases of the shared service suite, each a function of one [`ServiceRun`] (a service on one device). `cases` is their one list, by name and in the order the suite runs
//! them; `service_contract!` makes one `#[test]` for each name of it (`__dk_case_tests`), and `run_case` finds the case by name.
//!
//! - the cases of `contract` (`dkrt_test_support::contract::cases`): the ones that ran in the suite before it had names, run over this service's fixture.
//! - `idempotent`: loading what is loaded, removing twice and stopping twice change nothing.
//! - `pools`: a full pool refuses by name and changes nothing; every pool is empty after its modules leave.
//! - `hooks`: a hook that fires inside a call never enters the owner.
//! - `manifest`: what the row declares is what the manifest declares.
mod hooks;
mod idempotent;
mod manifest;
mod pools;

pub use hooks::*;
pub use idempotent::*;
pub use manifest::*;
pub use pools::*;

use crate::service_run::ServiceRun;
use dkrt_test_support::contract::{self, locked};
use dkrt_test_support::{rows_after_stop, state_round_trip, Provided, Recipe};

/// A case: what runs on one service on one device.
pub type Case = Box<dyn Fn(&ServiceRun)>;

/// The cases for the recipe `R`, by name, in the order the suite runs them. A case is added here, and its name in `__dk_case_tests`.
pub fn cases<R: Recipe>() -> Vec<(&'static str, Case)> {
    // the contract's own cases run under the lock of the service statics (a `Lifecycle` leaves the service empty when it is dropped)
    let mut all: Vec<(&'static str, Case)> = contract::cases::<Provided<R>>()
        .into_iter()
        .map(|(name, case)| {
            let run: Case = Box::new(move |run| {
                let _g = locked();
                case(&run.f)
            });
            (name, run)
        })
        .collect();
    // the state round trip and the rows after a stop take the lock themselves
    let own: [(&'static str, fn(&ServiceRun)); 9] = [
        ("state_round_trip", |run| state_round_trip::<R>(&run.f)),
        ("rows_after_stop", |run| rows_after_stop::<R>(&run.f)),
        (
            "loading_what_is_loaded_changes_nothing",
            loading_what_is_loaded_changes_nothing::<R>,
        ),
        (
            "removing_twice_changes_nothing",
            removing_twice_changes_nothing::<R>,
        ),
        (
            "stopping_twice_changes_nothing",
            stopping_twice_changes_nothing::<R>,
        ),
        (
            "a_full_pool_refuses_by_name_and_changes_nothing",
            a_full_pool_refuses_by_name_and_changes_nothing::<R>,
        ),
        (
            "every_pool_is_empty_after_its_modules_leave",
            every_pool_is_empty_after_its_modules_leave::<R>,
        ),
        (
            "a_hook_that_fires_inside_a_call_never_enters_the_owner",
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<R>,
        ),
        (
            "the_kinds_match_the_manifest",
            the_kinds_match_the_manifest::<R>,
        ),
    ];
    all.extend(own.map(|(name, case)| (name, Box::new(case) as Case)));
    all
}

/// The case called `name` for the recipe `R`.
pub fn case<R: Recipe>(name: &str) -> Option<Case> {
    cases::<R>()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, case)| case)
}

#[cfg(test)]
mod tests;
