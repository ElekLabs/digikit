//! The cases of the shared service suite, each a function of one [`ServiceRun`] (a service on one device). `cases` is their one list, by name and in the order the suite runs
//! them; `service_contract!` makes one `#[test]` for each name of it (`__dk_case_tests`), and `run_case` finds the case by name.
//!
//! - the cases of `contract` (`dkrt_test_support::contract::cases`, one list: `__dk_contract_cases!`): the ones that ran in the suite before it had names, run over this service's fixture.
//! - `idempotent`: loading what is loaded, removing twice and stopping twice change nothing.
//! - `parameters`: a service with the parameter store part: set and read back, the range, refusals, unload, reload and the barred tracks.
//! - `pools`: a full pool refuses by name and changes nothing; every pool is empty after its modules leave.
//! - `hooks`: a hook that fires inside a call never enters the owner.
//! - `manifest`: what the row declares is what the manifest declares.
mod hooks;
mod idempotent;
mod manifest;
mod parameters;
mod pools;

pub use hooks::*;
pub use idempotent::*;
pub use manifest::*;
pub use parameters::*;
pub use pools::*;

use crate::service_run::ServiceRun;
use dkrt_test_support::contract::{self, locked};
use dkrt_test_support::{Provided, Recipe};

/// A case: what runs on one service on one device.
pub type Case = Box<dyn Fn(&ServiceRun)>;

/// The cases for the recipe `R`, by name, in the order the suite runs them. The contract's cases come from `__dk_contract_cases!`, the suite's own from `__dk_case_tests!(@own ..)`: the `#[test]` functions are made from the same two lists.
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
    // the cases of this suite, from the one list (`__dk_case_tests!(@own ..)`)
    all.extend(crate::__dk_case_tests!(@own crate::__dk_case_tests, @vec R));
    all
}

/// The state round trip of the service, over the fixture of the run (it takes the lock itself).
pub fn state_round_trip<R: Recipe>(run: &ServiceRun) {
    dkrt_test_support::state_round_trip::<R>(&run.f)
}

/// The rows after a stop, over the fixture of the run (it takes the lock itself).
pub fn rows_after_stop<R: Recipe>(run: &ServiceRun) {
    dkrt_test_support::rows_after_stop::<R>(&run.f)
}

/// The service's work that outlives a call, over the fixture of the run (it takes the lock itself).
pub fn unload_in_the_middle_of_its_work<R: Recipe>(run: &ServiceRun) {
    dkrt_test_support::contract::unload_in_the_middle_of_its_work::<R>(&run.f)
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
