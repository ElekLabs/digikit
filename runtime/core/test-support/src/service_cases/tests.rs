//! Every new case is seen to fail: `toy` is a small service that passes them, and each fault of it breaks one case.
mod toy;

use crate::service_cases::*;
use crate::service_run::ServiceRun;
use toy::{run, Fault, ToyRecipe};

fn passes(case: fn(&ServiceRun), fault: Fault) {
    case(&run(fault));
}

#[test]
fn a_service_without_a_fault_passes_every_new_case() {
    for case in [
        loading_what_is_loaded_changes_nothing::<ToyRecipe>,
        removing_twice_changes_nothing::<ToyRecipe>,
        stopping_twice_changes_nothing::<ToyRecipe>,
        a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
        every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
        a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
        the_kinds_match_the_manifest::<ToyRecipe>,
    ] {
        passes(case, Fault::None);
    }
}

#[test]
#[should_panic(expected = "loading A twice differs")]
fn a_load_that_adds_again_is_seen() {
    passes(
        loading_what_is_loaded_changes_nothing::<ToyRecipe>,
        Fault::LoadAddsAgain,
    );
}

#[test]
#[should_panic(expected = "removing A twice differs")]
fn a_removal_that_counts_again_is_seen() {
    passes(
        removing_twice_changes_nothing::<ToyRecipe>,
        Fault::RemoveCountsAgain,
    );
}

#[test]
#[should_panic(expected = "a second stop made a call")]
fn a_stop_that_writes_each_time_is_seen() {
    passes(
        stopping_twice_changes_nothing::<ToyRecipe>,
        Fault::StopWritesEachTime,
    );
}

#[test]
#[should_panic(expected = "the load answered")]
fn a_full_pool_that_refuses_under_another_name_is_seen() {
    passes(
        a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
        Fault::FullAnswersOtherCode,
    );
}

#[test]
#[should_panic(expected = "changed the service")]
fn a_full_pool_that_refuses_after_writing_is_seen() {
    passes(
        a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
        Fault::FullWritesFirst,
    );
}

#[test]
#[should_panic(expected = "holds rows after its modules left")]
fn a_pool_that_keeps_a_row_is_seen() {
    passes(
        every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
        Fault::KeepsRow,
    );
}

#[test]
#[should_panic(expected = "entered the owner")]
fn a_hook_that_enters_the_owner_is_seen() {
    passes(
        a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
        Fault::HookEntersOwner,
    );
}

#[test]
#[should_panic(expected = "declare other record kinds")]
fn a_row_that_declares_other_kinds_than_the_manifest_is_seen() {
    passes(
        the_kinds_match_the_manifest::<ToyRecipe>,
        Fault::KindOfOtherLength,
    );
}

/// The list names each case once, and every name has a function.
#[test]
fn every_name_of_the_list_is_a_case_and_none_is_twice() {
    let mut seen = std::collections::BTreeSet::new();
    for name in NAMES {
        assert!(seen.insert(*name), "{name} is listed twice");
        assert!(case::<ToyRecipe>(name).is_some(), "{name} has no function");
    }
    assert!(case::<ToyRecipe>("a_case_nobody_wrote").is_none());
}
