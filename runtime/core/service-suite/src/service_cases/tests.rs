//! Every new case is seen to fail: `toy` is a small service that passes them, and each fault of it breaks one case. A fault is seen by the assertion of its own case: the tests
//! compare the whole message of the failure, so a second error on the way would show.
mod toy;

use crate::service_cases::*;
use crate::service_fixture::HeldPool;
use crate::service_run::ServiceRun;
use dkrt_test_support::contract::Module;
use std::panic::{catch_unwind, AssertUnwindSafe};
use toy::{claiming, claiming_others, run, run_shaped, Fault, Shape, ToyRecipe, HELD};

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
fn fails(case: impl Fn(&ServiceRun), fault: Fault, shape: Shape) -> String {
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
        counted: Some("chain:slots.total"),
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
        "toy (dt2): the pool `rows` (page_rows) is full, and the load answered -5, which does not say so (one of [-14, -24, -25])"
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
        "assertion `left == right` failed: toy (dt2): the pool `rows` (page_rows) holds rows after its modules left\n  left: Some(2)\n right: Some(0)"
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
        "toy (dt2): the pool `rows` (page_rows) is on this device and no example module takes rows of it: give a module of the fixture a record that does"
    );
    assert_eq!(
        fails(
            every_pool_is_empty_after_its_modules_leave::<ToyRecipe>,
            Fault::TakesNoRow,
            Shape::TABLE
        ),
        "toy (dt2): the pool `rows` (page_rows) is on this device and no example module takes rows of it"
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
fn a_hook_that_the_fixture_never_fires_is_a_failure_that_names_it() {
    assert_eq!(
        fails(
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>,
            Fault::HookNeverFires,
            Shape::TABLE
        ),
        "toy (dt2): the hook `cf.toy.hook.x` is declared in module.toml and the fixture's `hooks` does not say it: add `h.fire(\"cf.toy.hook.x\", || ..)` that calls the entry, or, when the entry is assembler that the host cannot run, `h.elsewhere(&[\"cf.toy.hook.x\"], reason)` with the reason and the tests that cover it"
    );
}

/// An entry that cannot run on the host is listed with its reason: the hook is then fired once to see that it still does not run, and the case says what it did not judge.
#[test]
fn a_hook_listed_as_judged_elsewhere_that_does_not_run_passes_and_says_so() {
    let mut run = run_shaped(Fault::HookNeverFires, Shape::TABLE);
    run.hooks
        .elsewhere(&["cf.toy.hook.x"], "its entry is assembler");
    a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["a hook that fires inside a call never enters the owner: the hook `cf.toy.hook.x` does not run on the host, the fixture says: its entry is assembler"]
    );
}

/// A name that is no hook of `module.toml` is a stale entry, whether the fixture fires it or lists it.
#[test]
fn a_stale_entry_of_the_hooks_is_a_failure() {
    let fail = |say: fn(&mut crate::service_hooks::Hooks)| {
        let mut run = run_shaped(Fault::None, Shape::TABLE);
        say(&mut run.hooks);
        let e = catch_unwind(AssertUnwindSafe(|| {
            a_hook_that_fires_inside_a_call_never_enters_the_owner::<ToyRecipe>(&run)
        }))
        .expect_err("the stale entry passed");
        e.downcast_ref::<String>().cloned().expect("a text")
    };
    let gone = "toy (dt2): the fixture's `hooks` names `cf.toy.hook.y`, and module.toml has no such hook: remove it";
    assert_eq!(
        fail(|h| {
            h.elsewhere(&["cf.toy.hook.y"], "typo");
        }),
        gone
    );
    assert_eq!(
        fail(|h| {
            h.fire("cf.toy.hook.y", || {});
        }),
        gone
    );
}

/// A hook said twice is a mistake of the fixture, not a pass.
#[test]
#[should_panic(expected = "the hook `cf.toy.hook.x` is said twice in the fixture's `hooks`")]
fn a_hook_said_twice_is_refused() {
    let mut run = run_shaped(Fault::None, Shape::TABLE);
    run.hooks.elsewhere(&["cf.toy.hook.x"], "assembler");
}

const NEVER_CLAIMED: &str = "toy (dt2): the pool `slots` is on this device and the service never claims it (`pool_claim`) while modules A and B load, so no service code is run against it: if the service keeps the limit itself, list it in `pools_held_by_the_service` of the fixture; if only the package manager judges it at load, list it in `pools_judged_elsewhere` with that reason";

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

/// A toy that keeps 3 items itself, with `limit` in its manifest and the two modules of the fixture.
fn holds(limit: &'static str, full: fn() -> Module, over: fn() -> Module) -> ServiceRun {
    let shape = Shape {
        counted: Some(limit),
        runtime_claim: false,
        keeps: Some(3),
        ..Shape::COUNTED
    };
    let mut run = run_shaped(Fault::None, shape);
    run.held.push(HeldPool {
        pool: "slots",
        full: full(),
        again: claiming_others::<3>(),
        over: over(),
    });
    run
}

/// The limit of `module.toml` and the one the code keeps are compared: each way they can differ is a failure that says which.
#[test]
fn a_limit_that_the_code_keeps_and_module_toml_does_not_declare_is_seen() {
    let run = holds("3", claiming::<3>, claiming::<4>);
    a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run);
    every_pool_is_empty_after_its_modules_leave::<ToyRecipe>(&run);
    let fail = |run: ServiceRun| {
        let e = catch_unwind(AssertUnwindSafe(|| {
            a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run)
        }))
        .expect_err("the difference passed");
        e.downcast_ref::<String>().cloned().expect("a text")
    };
    let declared_5 = fail(holds("5", claiming::<3>, claiming::<4>));
    assert!(
        declared_5.contains("module.toml declares 5, and the fixture's modules claim 3 (`full`)"),
        "{declared_5}"
    );
    let smaller = fail(holds("5", claiming::<5>, claiming::<6>));
    assert!(
        smaller.contains("the code keeps a smaller number"),
        "{smaller}"
    );
    // `over` is one unit more than the limit: with more, a code that keeps a number in between would pass
    let too_far = fail(holds("3", claiming::<3>, claiming::<5>));
    assert!(too_far.contains("5 (`over`)"), "{too_far}");
    let larger = fail(holds("2", claiming::<2>, claiming::<3>));
    assert!(
        larger.contains("the code keeps a larger number"),
        "{larger}"
    );
}

/// A service that keeps the limit itself and never gives its items back fills the pool: another module, with other keys in another place, is refused.
#[test]
fn a_kept_item_that_is_never_given_back_is_seen() {
    let run = holds("3", claiming::<3>, claiming::<4>);
    toy::set_fault(Fault::KeptNeverReleased);
    let e = catch_unwind(AssertUnwindSafe(|| {
        every_pool_is_empty_after_its_modules_leave::<ToyRecipe>(&run)
    }))
    .expect_err("the leak passed");
    assert_eq!(
        e.downcast_ref::<String>().expect("a text"),
        "assertion `left == right` failed: toy (dt2): the pool `slots` holds units after its modules left: `again` is refused\n  left: -16\n right: 0"
    );
}

/// A service that claims at run time is not one that keeps the limit itself: the entry would replace the case that judges its claims.
#[test]
fn a_held_pool_that_the_service_claims_at_run_time_is_a_failure() {
    let shape = Shape {
        keeps: Some(3),
        ..Shape::COUNTED
    };
    let mut run = run_shaped(Fault::None, shape);
    run.held.push(HeldPool {
        pool: "slots",
        full: claiming::<3>(),
        again: claiming_others::<3>(),
        over: claiming::<4>(),
    });
    let e = catch_unwind(AssertUnwindSafe(|| {
        a_full_pool_refuses_by_name_and_changes_nothing::<ToyRecipe>(&run)
    }))
    .expect_err("the claims passed");
    assert_eq!(
        e.downcast_ref::<String>().expect("a text"),
        "assertion `left == right` failed: toy (dt2): the pool `slots`: the fixture lists it in `pools_held_by_the_service`, and the service claims 3 unit(s) of it at run time (`pool_claim`): remove the entry\n  left: 3\n right: 0"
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
        fails(
            &*case::<ToyRecipe>("leaves_no_residue").expect("a case"),
            Fault::None,
            Shape::TABLE
        ),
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

/// The list names each case once.
#[test]
fn no_case_is_listed_twice() {
    let mut seen = std::collections::BTreeSet::new();
    for (name, _) in cases::<ToyRecipe>() {
        assert!(seen.insert(name), "{name} is listed twice");
    }
    assert!(case::<ToyRecipe>("a_case_nobody_wrote").is_none());
}

#[allow(dead_code)]
fn unused() {
    let _ = run(Fault::None);
}

// ---- parameters

/// A case by name, with the fault that it has to see.
type Faulted = (&'static str, fn(&ServiceRun), Fault);

const PARAMETER_CASES: [Faulted; 6] = [
    (
        "read back",
        what_is_set_is_read_back::<ToyRecipe>,
        Fault::SharesRowCode,
    ),
    (
        "range",
        the_range_limits_a_set::<ToyRecipe>,
        Fault::StatesAWiderRange,
    ),
    (
        "refused",
        a_refused_set_writes_nothing::<ToyRecipe>,
        Fault::WritesAndRefuses,
    ),
    (
        "unload",
        after_unload_the_parameter_is_gone::<ToyRecipe>,
        Fault::KeepsParameters,
    ),
    (
        "reload",
        after_a_reload_the_same_id_works::<ToyRecipe>,
        Fault::IdChangesOnReload,
    ),
    (
        "barred",
        a_barred_track_is_refused::<ToyRecipe>,
        Fault::CallsATrackKit,
    ),
];

#[test]
fn a_store_without_a_fault_passes_every_parameter_case() {
    for (name, case, _) in PARAMETER_CASES {
        let run = run_shaped(Fault::None, Shape::PARAMETERS);
        case(&run);
        assert_eq!(run.skipped(), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn each_parameter_case_sees_its_fault() {
    for (name, case, fault) in PARAMETER_CASES {
        let run = run_shaped(fault, Shape::PARAMETERS);
        assert!(
            catch_unwind(AssertUnwindSafe(|| case(&run))).is_err(),
            "{name} did not see {fault:?}"
        );
    }
}

#[test]
fn a_service_without_the_part_says_that_the_cases_do_not_apply() {
    let run = run_shaped(Fault::None, Shape::BARE);
    what_is_set_is_read_back::<ToyRecipe>(&run);
    assert_eq!(
        run.skipped(),
        ["parameters: the row has no ParameterStore part"]
    );
}
