//! Every new case is seen to fail: `toy` is a small service that passes them, and each fault of it breaks one case. A fault is seen by the assertion of its own case: the tests
//! compare the whole message of the failure, so a second error on the way would show.
mod toy;

use crate::service_cases::*;
use crate::service_run::ServiceRun;
use std::panic::{catch_unwind, AssertUnwindSafe};
use toy::{run, run_shaped, Fault, Shape, ToyRecipe};

const ALL: [fn(&ServiceRun); 7] = [
    loading_what_is_loaded_changes_nothing::<ToyRecipe>,
    removing_twice_changes_nothing::<ToyRecipe>,
    stopping_twice_changes_nothing::<ToyRecipe>,
    a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
    every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
    a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
    the_kinds_match_the_manifest::<ToyRecipe>,
];

/// The message of the failure of `case` on the toy of `shape` with `fault`; the case must fail.
fn fails(case: fn(&ServiceRun), fault: Fault, shape: Shape) -> String {
    let run = run_shaped(fault, shape);
    let e =
        catch_unwind(AssertUnwindSafe(|| case(&run))).expect_err("the case did not see the fault");
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
        .expect("a text")
}

#[test]
fn a_service_without_a_fault_passes_every_new_case() {
    let profile = Shape {
        counted: Some("profile:fx_slots"),
        ..Shape::COUNTED
    };
    for shape in [Shape::TABLE, Shape::COUNTED, profile, Shape::BARE] {
        for case in ALL {
            case(&run_shaped(Fault::None, shape));
        }
    }
}

#[test]
fn a_load_that_adds_again_is_seen() {
    assert_eq!(
        fails(
            loading_what_is_loaded_changes_nothing::<ToyRecipe>,
            Fault::LoadAddsAgain,
            Shape::TABLE
        ),
        "toy (dt2): loading A twice differs from loading it once\n  state [1, 100, 0] -> [1, 100, 1, 100, 0]\n"
    );
}

#[test]
fn a_removal_that_counts_again_is_seen() {
    assert_eq!(
        fails(
            removing_twice_changes_nothing::<ToyRecipe>,
            Fault::RemoveCountsAgain,
            Shape::TABLE
        ),
        "toy (dt2): removing A twice differs from removing it once\n  state [41] -> [42]\n"
    );
}

#[test]
fn a_stop_that_writes_each_time_is_seen() {
    assert_eq!(
        fails(
            stopping_twice_changes_nothing::<ToyRecipe>,
            Fault::StopWritesEachTime,
            Shape::TABLE
        ),
        "toy: a second stop made a call on the core or wrote a word"
    );
}

#[test]
fn a_full_pool_that_refuses_under_another_name_is_seen() {
    assert_eq!(
        fails(
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
            Fault::FullAnswersOtherCode,
            Shape::TABLE
        ),
        "toy (dt2): the pool `rows` (toy_rows) is full, and the load answered -5, which does not say so (one of [-14])"
    );
}

#[test]
fn a_full_pool_that_refuses_after_writing_is_seen() {
    assert_eq!(
        fails(
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
            Fault::FullWritesFirst,
            Shape::TABLE
        ),
        "toy (dt2): a refusal by the full pool `rows` changed the service\n  mem 3000: 0x0 -> 0x100\n"
    );
}

#[test]
fn a_pool_that_keeps_a_row_is_seen() {
    assert_eq!(
        fails(
            every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
            Fault::KeepsRow,
            Shape::TABLE
        ),
        "assertion `left == right` failed: toy (dt2): the pool `rows` (toy_rows) holds rows after its modules left\n  left: Some(2)\n right: Some(0)"
    );
}

#[test]
fn a_hook_that_enters_the_owner_is_seen() {
    assert_eq!(
        fails(
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
            Fault::HookEntersOwner,
            Shape::TABLE
        ),
        "assertion `left == right` failed: toy (dt2): the hook `cf.toy.hook.x` entered the owner inside a part call\n  left: 1\n right: 0"
    );
}

#[test]
fn a_row_that_declares_other_kinds_than_the_manifest_is_seen() {
    assert_eq!(
        fails(
            the_kinds_match_the_manifest::<ToyRecipe>,
            Fault::KindOfOtherLength,
            Shape::TABLE
        ),
        "assertion `left == right` failed: toy: the service! call and dks/module.toml declare other record kinds\n  left: [(1, 12)]\n right: [(1, 16)]"
    );
}

#[test]
fn a_table_pool_that_no_module_fills_is_a_failure_that_names_it() {
    assert_eq!(
        fails(
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
            Fault::TakesNoRow,
            Shape::TABLE
        ),
        "toy (dt2): the pool `rows` (toy_rows) is on this device and no example module takes rows of it: give a module of the fixture a record that does"
    );
    assert_eq!(
        fails(
            every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
            Fault::TakesNoRow,
            Shape::TABLE
        ),
        "toy (dt2): the pool `rows` (toy_rows) is on this device and no example module takes rows of it"
    );
}

#[test]
fn a_hook_that_the_fixture_never_fires_is_a_failure_that_names_it() {
    assert_eq!(
        fails(
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
            Fault::HookNeverFires,
            Shape::TABLE
        ),
        "toy (dt2): the hook `cf.toy.hook.x` is declared in module.toml and the fixture never fired it (its `fire_hook` answered false)"
    );
}

#[test]
fn a_counted_pool_that_no_record_claims_is_a_failure_that_names_it() {
    let shape = Shape {
        record_claims: false,
        runtime_claim: false,
        ..Shape::COUNTED
    };
    assert_eq!(
        fails(
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
            Fault::None,
            shape
        ),
        "toy (dt2): the pool `slots` is on this device (limit 3) and no example module fills it: no record of the fixture's modules claims it, and the service made no `pool_claim` of it"
    );
}

#[test]
fn a_counted_pool_that_the_service_refuses_under_another_name_is_seen() {
    assert_eq!(
        fails(
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
            Fault::ClaimAnswersOtherCode,
            Shape::COUNTED
        ),
        "toy (dt2): the pool `slots` is full, and the service's claim answered -5, which does not say so (one of [-78, -16])"
    );
}

#[test]
fn a_counted_pool_that_the_service_keeps_claimed_is_seen() {
    assert_eq!(
        fails(
            every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
            Fault::ClaimNeverReleased,
            Shape::COUNTED
        ),
        "assertion `left == right` failed: toy (dt2): the service still holds units of the pool `slots` after its modules left\n  left: 2\n right: 0"
    );
}

/// A part that does not apply says so by name with the reason from the service's own declaration.
#[test]
fn a_service_with_no_pool_and_no_hook_says_what_does_not_apply_and_why() {
    let run = run_shaped(Fault::None, Shape::BARE);
    for case in ALL {
        case(&run);
    }
    assert_eq!(
        run.skipped(),
        [
            "a full pool refuses by name: no [[service.resource]] in module.toml",
            "every pool is empty after its modules leave: no [[service.resource]] in module.toml",
            "a hook that fires inside a call never enters the owner: no [[hook]] in module.toml",
        ]
    );
}

/// A pool of the ledger that is tested says nothing of what the host cannot judge, and a pool that is not on the device is named.
#[test]
fn a_pool_not_on_the_device_or_not_judged_by_a_host_test_is_named() {
    let shape = Shape {
        counted: Some("0"),
        ..Shape::COUNTED
    };
    let run = run_shaped(Fault::None, shape);
    a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["a full pool refuses by name, the pool `slots`: not on this device: its limit is 0 here"]
    );
    let shape = Shape {
        counted: Some("init"),
        ..Shape::COUNTED
    };
    let run = run_shaped(Fault::None, shape);
    a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["a full pool refuses by name, the pool `slots`, the ledger: its limit is given by the service at `start` (`init`): a host test cannot read it"]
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

#[allow(dead_code)]
fn unused() {
    let _ = run(Fault::None);
}
