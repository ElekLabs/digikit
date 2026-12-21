//! Every new case is seen to fail: `toy` is a small service that passes them, and each fault of it breaks one case. A fault is seen by the assertion of its own case: the tests
//! compare the whole message of the failure, so a second error on the way would show.
mod toy;

use crate::service_cases::*;
use crate::service_run::ServiceRun;
use std::panic::{catch_unwind, AssertUnwindSafe};
use toy::{run, run_shaped, Fault, Shape, ToyRecipe, HELD};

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

/// A hook declared for another device is not judged on this one, and it is named with the reason.
#[test]
fn a_hook_for_another_device_is_not_judged_here() {
    let shape = Shape {
        hook_for: Some("dn2"),
        ..Shape::TABLE
    };
    let run = run_shaped(Fault::HookNeverFires, shape);
    a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["a hook that fires inside a call never enters the owner: no [[hook]] of module.toml is for dt2: [\"cf.toy.hook.x\"]"]
    );
}

#[test]
fn a_fire_hook_that_answers_true_and_calls_nothing_is_seen() {
    assert_eq!(
        fails(
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
            Fault::HookDoesNothing,
            Shape::TABLE
        ),
        "toy (dt2): the hook `cf.toy.hook.x` is declared in module.toml and its entry did not run on the host (`fire_hook` answered true, `hook_calls` did not rise): if the entry is assembler that the host cannot run, list it in `hooks_judged_elsewhere` of the fixture with the reason and the tests that cover it; otherwise `fire_hook` must call the entry and `hook_calls` must count its calls"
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
        "toy (dt2): the hook `cf.toy.hook.x` is declared in module.toml and its entry did not run on the host (`fire_hook` answered false, `hook_calls` did not rise): if the entry is assembler that the host cannot run, list it in `hooks_judged_elsewhere` of the fixture with the reason and the tests that cover it; otherwise `fire_hook` must call the entry and `hook_calls` must count its calls"
    );
}

/// An entry that cannot run on the host is listed with its reason: the hook is then fired once to see that it still does not run, and the case says what it did not judge.
#[test]
fn a_hook_listed_as_judged_elsewhere_that_does_not_run_passes_and_says_so() {
    let mut run = run_shaped(Fault::HookNeverFires, Shape::TABLE);
    run.hooks_judged_elsewhere = &[("cf.toy.hook.x", "its entry is assembler")];
    a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["a hook that fires inside a call never enters the owner: the hook `cf.toy.hook.x` does not run on the host, the fixture says: its entry is assembler"]
    );
}

/// A listed hook that runs on the host, and a name that is no hook of `module.toml`, are stale entries.
#[test]
fn a_stale_entry_of_the_hook_list_is_a_failure() {
    let fail = |list: &'static [(&'static str, &'static str)]| {
        let mut run = run_shaped(Fault::None, Shape::TABLE);
        run.hooks_judged_elsewhere = list;
        let e = catch_unwind(AssertUnwindSafe(|| {
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>(&run)
        }))
        .expect_err("the stale entry passed");
        e.downcast_ref::<String>().cloned().expect("a text")
    };
    assert_eq!(
        fail(&[("cf.toy.hook.x", "assembler")]),
        "toy (dt2): the fixture lists the hook `cf.toy.hook.x` in `hooks_judged_elsewhere`, and its entry runs on the host (`hook_calls` rose): remove the entry"
    );
    assert_eq!(
        fail(&[("cf.toy.hook.y", "typo")]),
        "toy (dt2): the fixture lists the hook `cf.toy.hook.y` in `hooks_judged_elsewhere`, and module.toml has no such hook: remove the entry"
    );
}

const NEVER_CLAIMED: &str = "toy (dt2): the pool `slots` is on this device and the service never claims it (`pool_claim`) while modules A and B load, so no service code is run against it: if only the package manager judges it at load, list it in `pools_judged_elsewhere` of the fixture with that reason";

/// The hole: a counted pool passed although no service code ran against it.
#[test]
fn a_counted_pool_that_the_service_never_claims_is_a_failure_that_says_what_to_add() {
    let shape = Shape {
        runtime_claim: false,
        ..Shape::COUNTED
    };
    for case in [
        a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
        every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
    ] {
        assert_eq!(fails(case, Fault::None, shape), NEVER_CLAIMED);
    }
}

/// A pool that only the package manager judges is listed with its reason, and then it is said by name.
#[test]
fn a_counted_pool_the_fixture_lists_is_named_with_its_reason() {
    let shape = Shape {
        runtime_claim: false,
        ..Shape::COUNTED
    };
    let mut run = run_shaped(Fault::None, shape);
    run.judged_elsewhere = &[("slots", "the package manager judges it at load")];
    a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run);
    every_pool_is_empty_after_its_modules_leave::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        [
            "a full pool refuses by name, the pool `slots`: judged elsewhere, the fixture says: the package manager judges it at load",
            "every pool is empty after its modules leave, the pool `slots`: judged elsewhere, the fixture says: the package manager judges it at load",
        ]
    );
}

/// A listed pool that the service does claim at run time, a name that is no pool and a table pool are stale entries.
#[test]
fn a_stale_entry_of_the_list_is_a_failure() {
    let fail = |shape: Shape, list: &'static [(&'static str, &'static str)]| {
        let mut run = run_shaped(Fault::None, shape);
        run.judged_elsewhere = list;
        let e = catch_unwind(AssertUnwindSafe(|| {
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run)
        }))
        .expect_err("the stale entry passed");
        e.downcast_ref::<String>().cloned().expect("a text")
    };
    assert_eq!(
        fail(Shape::COUNTED, &[("slots", "judged by the package manager")]),
        "toy (dt2): the fixture lists the pool `slots` in `pools_judged_elsewhere`, and the service claims 2 unit(s) of it at run time (`pool_claim`): remove the entry"
    );
    assert_eq!(
        fail(Shape::COUNTED, &[("slotz", "typo")]),
        "toy (dt2): the fixture lists the pool `slotz` in `pools_judged_elsewhere`, and module.toml has no such pool: remove the entry"
    );
    assert_eq!(
        fail(Shape::TABLE, &[("rows", "a table")]),
        "toy (dt2): the fixture lists the pool `rows` in `pools_judged_elsewhere`, and it is a table pool, which the suite judges itself: remove the entry"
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
        "toy (dt2): the pool `slots` is full, and the service's claim answered -5, which does not say so (one of [-78])"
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

/// A pool that is not on the device is named with the reason of the device's own data.
#[test]
fn a_pool_not_on_the_device_is_named() {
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
}

/// A pool a host test cannot judge (`draws_from`) is written in the fixture with its reason, or the case fails and names it.
#[test]
fn a_pool_the_host_cannot_judge_is_listed_or_a_failure() {
    let shape = Shape {
        unjudged: true,
        ..Shape::COUNTED
    };
    assert_eq!(
        fails(
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>,
            Fault::None,
            shape
        ),
        "toy (dt2): the pool `borrowed` draws from `slots`, whose limit a host test does not model, so the suite does not run it: list it in `pools_judged_elsewhere` of the fixture with the reason"
    );
    let mut run = run_shaped(Fault::None, shape);
    run.judged_elsewhere = &[("borrowed", "the package manager counts it against `slots`")];
    a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["a full pool refuses by name, the pool `borrowed`: judged elsewhere, the fixture says: the package manager counts it against `slots` (draws from `slots`, whose limit a host test does not model)"]
    );
}

/// The hole: a service that has state and gives no module that differs from `a` passed every residue check. Now the fixture says which (`Changed`), and a module that equals `a`
/// with no reason in `salt_same` fails.
#[test]
fn a_service_with_state_and_a_changed_module_equal_to_a_is_seen() {
    assert_eq!(
        fails(leaves_no_residue::<ToyRecipe>, Fault::None, Shape::TABLE),
        "toy: a2 loads to the same state as A: the comparison cannot see a leftover"
    );
}

/// Every case leaves the service as it found it, so the next case of the same process starts clean: ten rounds of the cases, and a case that panics.
#[test]
fn every_case_leaves_the_service_empty_for_the_next_in_the_process() {
    for _ in 0..10 {
        for shape in [Shape::TABLE, Shape::COUNTED] {
            for case in ALL {
                case(&run_shaped(Fault::None, shape));
                assert_eq!(HELD.with(|h| h.get()), 0, "a case left an item loaded");
            }
        }
    }
    let run = run_shaped(Fault::FullWritesFirst, Shape::TABLE);
    let _ = catch_unwind(AssertUnwindSafe(|| {
        a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run)
    }));
    assert_eq!(
        HELD.with(|h| h.get()),
        0,
        "a case that panicked left an item loaded"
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
