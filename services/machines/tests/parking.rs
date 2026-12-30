//! The parking passes (`module_records/parking`): the numbers of absent modules get placeholder rows when the loader is idle and a row is free.
mod fixture;

use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::I_VFREE;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::profiles::{DN2, DT2};
use dkrt_svc_machines::voices::dsp::dyndsp;
use dkrt_test_support::contract::Lifecycle;
use dkrt_test_support::Driver;
use dkrt_test_support::Provided;
pub use fixture::file::*;
use fixture::*;

#[test]
fn a_number_in_the_map_that_no_module_has_reads_missing_and_is_parked_once_the_loader_is_idle() {
    use dkrt_abi::dsp::{PH_IDLE, PLACEHOLDER_OWNER, PLACEHOLDER_PC};
    use dkrt_abi::service::tick_phase;
    use dkrt_test_support::contract::locked;
    let _g = locked();
    for dev in [DT2.id, DN2.id] {
        let f = fixture(dev);
        // the boot's settle numbered A and B (the map holds both), and neither loaded: a module not on the card, or one that failed before its rows were written
        let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
        let tick = || unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
        // the loader is busy with a module: the machine rows are written, the voice rows wait
        l.core.dsp().phase = PH_IDLE + 1;
        tick();
        assert!(
            !missing_row(&l.core).2,
            "dev {dev}: no MISSING row before the voice row is parked"
        );
        assert!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).is_empty());
        l.core.dsp().phase = PH_IDLE;
        tick();
        let rows = rows_owned_by(&l.core, PLACEHOLDER_OWNER);
        assert_eq!(
            rows.len() as u32,
            numbers().map_used(),
            "dev {dev}: one parked row for each absent number"
        );
        let d = row_table();
        for r in &rows {
            assert_eq!(d.row_pc[*r], PLACEHOLDER_PC);
            assert_eq!(
                voice_row_word(&l.core, *r, 10),
                Some(d.row_type[*r]),
                "disabled"
            );
            assert_eq!(voice_row_word(&l.core, *r, 0), Some(d.row_type[*r]));
        }
        // nothing more is written by another pass
        let writes = l.core.link.borrow().t.wire.len();
        tick();
        assert_eq!(l.core.link.borrow().t.wire.len(), writes);
        // A loads: it takes its placeholder and its machine row is its own again
        assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
        assert_eq!(
            rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(),
            rows.len() - 1
        );
        let own = missing_row(&l.core);
        assert_eq!(
            (own.0, own.1),
            (false, false),
            "the row is A's own: listed, its own text"
        );
        tick();
        assert_eq!(
            rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(),
            rows.len() - 1
        );
        assert_eq!(rows_owned_by(&l.core, 1).len(), 1);
        l.unload(0);
    }
}

#[test]
fn a_removal_writes_missing_only_when_a_voice_row_is_parked_and_a_busy_loader_is_bounded() {
    use dkrt_abi::dsp::{PH_IDLE, PLACEHOLDER_OWNER};
    use dkrt_abi::service::tick_phase;
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    let tick = || unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
    let whys = || {
        l.core
            .calls
            .borrow()
            .iter()
            .filter_map(|c| match c {
                dkrt_test_support::ServiceCall::Log { kind, args, .. }
                    if *kind == dkrt_sdk::logk::MACHINE_TYPE_EVICTED =>
                {
                    Some(args[2])
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // the unload of a module whose voice row was never published: no voice row stands for the number, so the row is the gap row, not MISSING
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    // claimed again and never published, as a load whose publication never ran leaves the rows
    unsafe { l.driver.dsp_release(&l.core, 0) };
    l.claim_only(0, &f.a);
    l.unload(0);
    assert!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).is_empty());
    assert!(
        !missing_row(&l.core).2,
        "no MISSING row without a voice row"
    );
    // the loader stays busy: nothing is parked, the row stays a gap row, and after the bound one event says why (once)
    l.core.dsp().phase = PH_IDLE + 1;
    for _ in 0..1799 {
        tick();
    }
    assert!(whys().is_empty());
    tick();
    tick();
    assert_eq!(
        whys().iter().filter(|w| **w == 4).count() as u32,
        numbers().map_used(),
        "one event for each held number, logged once"
    );
    assert!(!missing_row(&l.core).2);
    // the loader is idle again: the number is parked and reads MISSING
    l.core.dsp().phase = PH_IDLE;
    tick();
    assert!(missing_row(&l.core).2);
    assert_eq!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER).len() as u32,
        numbers().map_used()
    );
}

/// The parking passes belong to a plan of the numbers: a new plan (`settle`) starts them again, and the end of a reload (`reload_done`) forgets the tries.
#[test]
fn settle_forgets_the_parking_state_of_the_earlier_plan() {
    use dkrt_abi::dsp::PH_IDLE;
    use dkrt_abi::service::tick_phase;
    use dkrt_test_support::contract::locked;
    use dkrt_test_support::SettleBacking;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    assert_eq!(l.load(0, &f.a), dkrt_sdk::OK);
    // claimed again and never published, as a load whose publication never ran leaves the rows
    unsafe { l.driver.dsp_release(&l.core, 0) };
    l.claim_only(0, &f.a);
    l.unload(0);
    // a busy loader: every pass counts
    l.core.dsp().phase = PH_IDLE + 1;
    for _ in 0..3 {
        unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
    }
    let seen = || {
        l.driver
            .with_instance(|m| (m.parking().busy_passes(), m.parking().tries()))
    };
    assert_eq!(seen().0, 3, "the passes are counted");
    unsafe { l.driver.settle(&l.core, &SettleBacking::new().ctx()) };
    assert_eq!(seen(), (0, 0), "a new plan starts them again");
}

#[test]
fn a_real_load_takes_the_row_of_a_placeholder_and_the_number_is_parked_again_when_a_row_frees() {
    use dkrt_abi::dsp::PLACEHOLDER_OWNER;
    use dkrt_abi::service::tick_phase;
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    let tick = || unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
    // every row is a placeholder: the boot's numbers (A, B and the refused module) are absent
    tick();
    let held = numbers().map_used() as usize;
    assert_eq!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(), held);
    let free = unsafe { dkrt_abi::mem::iw(dyndsp(&l.core), I_VFREE) } as usize;
    // modules of numbers that have no row (pinned, in no map entry) load until the rows are full: a placeholder gives way to a real load, never the other way
    for (rec, keys) in [
        (2usize, keys_pinned_other as fn() -> KeysCopy),
        (3, keys_pinned_third),
        (4, keys_pinned_last),
    ] {
        let m = module(rec as u32, keys, sine, 3);
        assert_eq!(
            l.load(rec, &m),
            dkrt_sdk::OK,
            "a placeholder gives way to a real load"
        );
    }
    assert_eq!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(),
        held.min(free - 3)
    );
    // the number that lost its row: the gap row and an error event
    let gave: Vec<(u32, u32)> = l
        .core
        .calls
        .borrow()
        .iter()
        .filter_map(|c| match c {
            dkrt_test_support::ServiceCall::Log { kind, args, .. }
                if *kind == dkrt_sdk::logk::MACHINE_TYPE_EVICTED =>
            {
                Some((args[1], args[2]))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        gave.len(),
        held + 3 - free,
        "one event for each row a load took"
    );
    assert_eq!(gave[0].1, 1, "reason: a real load took the row");
    let lost = gave[0].0;
    assert!(rows_owned_by(&l.core, PLACEHOLDER_OWNER)
        .iter()
        .all(|r| row_table().row_type[*r] != lost));
    tick();
    assert_eq!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(),
        held.min(free - 3),
        "no row is free: the number stays without one"
    );
    // a module goes: its row is free, and the number is parked again at the next pass
    l.unload(4);
    tick();
    assert_eq!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(),
        held.min(free - 2)
    );
    l.unload(3);
    l.unload(2);
}

#[test]
fn a_boot_that_fits_exactly_loads_every_selected_module_beside_a_parked_number() {
    use dkrt_abi::dsp::PLACEHOLDER_OWNER;
    use dkrt_abi::service::tick_phase;
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    let free = unsafe { dkrt_abi::mem::iw(dyndsp(&l.core), I_VFREE) } as usize;
    // the first passes: the boot's loads are not over (a load is in flight), nothing is parked, so no placeholder stands in the way of a later module
    l.core.boot_index.set(0);
    unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
    assert!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).is_empty());
    l.core.boot_index.set(u32::MAX);
    // `free` modules fill every row: the boot fits exactly, and one more number is held for an absent module
    let mods = [(0usize, &f.a), (1, &f.b)];
    for (rec, m) in mods {
        assert_eq!(l.load(rec, m), dkrt_sdk::OK);
    }
    let p1 = module(2, keys_pinned_other, sine, 3);
    let p2 = module(3, keys_pinned_third, sine, 4);
    assert_eq!(l.load(2, &p1), dkrt_sdk::OK);
    assert_eq!(l.load(3, &p2), dkrt_sdk::OK);
    assert_eq!(free, 4);
    unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
    assert!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER).is_empty(),
        "no free row: no placeholder, every module loaded"
    );
    for rec in (0..4).rev() {
        l.unload(rec);
    }
}

#[test]
fn the_parked_rows_of_absent_numbers_are_bounded_by_the_free_rows_and_no_pass_runs_during_a_live_operation(
) {
    use dkrt_abi::dsp::PLACEHOLDER_OWNER;
    use dkrt_abi::service::tick_phase;
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    let tick = || unsafe { l.driver.tick(&l.core, tick_phase::LAST) };
    // a live operation: nothing is written
    l.core.live_op.set(1);
    tick();
    assert!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).is_empty());
    assert!(!missing_row(&l.core).2, "no MISSING row was written");
    l.core.live_op.set(0);
    // only one voice row is free: the first absent number is parked, the other waits without an error (it plays what a gap row plays until a row is free)
    let free = unsafe { dkrt_abi::mem::iw(dyndsp(&l.core), I_VFREE) } as usize;
    // modules of pinned numbers take every other row
    let pinned = [
        keys_pinned_other as fn() -> KeysCopy,
        keys_pinned_third,
        keys_pinned_last,
    ];
    assert_eq!(free, pinned.len() + 1);
    for (i, keys) in pinned.into_iter().enumerate() {
        let m = module(i as u32 + 2, keys, sine, 3);
        assert_eq!(l.load(i + 2, &m), dkrt_sdk::OK);
    }
    tick();
    assert_eq!(rows_owned_by(&l.core, PLACEHOLDER_OWNER).len(), 1);
    // the numbers without a row keep the gap row (not MISSING: that would play the stock sound), and one error event for each says why
    let events = || {
        l.core
            .calls
            .borrow()
            .iter()
            .filter_map(|c| match c {
                dkrt_test_support::ServiceCall::Log { kind, args, .. }
                    if *kind == dkrt_sdk::logk::MACHINE_TYPE_EVICTED =>
                {
                    Some((args[1], args[2]))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let held = numbers().map_used() as usize;
    assert_eq!(
        events().len(),
        held - 1,
        "one event for each number without a row"
    );
    assert!(
        events().iter().all(|(_, why)| *why == 2),
        "the reason is: no free row"
    );
    tick();
    assert_eq!(
        events().len(),
        held - 1,
        "an event is logged once, not at every pass"
    );
    for rec in 2..5 {
        l.unload(rec);
    }
    tick();
    assert_eq!(
        rows_owned_by(&l.core, PLACEHOLDER_OWNER).len() as u32,
        numbers().map_used()
    );
}

#[test]
fn many_types_loaded_and_reloaded_do_not_use_up_the_voice_rows() {
    use dkrt_test_support::contract::locked;
    let _g = locked();
    let f = fixture(DT2.id);
    let l = Lifecycle::<Provided<MachinesRecipe>>::new(&f);
    let used = |l: &Lifecycle<Provided<MachinesRecipe>>| unsafe {
        dkrt_test_support::subject::<dkrt_svc_machines::machines::Machines, _>(|m| {
            m.voices().rows_counts(&l.core)
        })
        .1
    };
    for round in 0..24 {
        for (rec, m) in [(0usize, &f.a), (1, &f.b)] {
            assert_eq!(
                l.load(rec, m),
                dkrt_sdk::OK,
                "round {round}: a load is refused for rows"
            );
        }
        // a reload of each, then the plain unload of the boot's failure path
        for rec in 0..2 {
            l.core.live_op.set(1);
            l.unload(rec);
            assert_eq!(
                l.load(rec, if rec == 0 { &f.a } else { &f.b }),
                dkrt_sdk::OK
            );
            unsafe { l.driver.live_done(&l.core) };
            l.core.live_op.set(0);
        }
        assert_eq!(
            used(&l),
            2,
            "round {round}: two voice rows, no placeholder left"
        );
        l.unload(0);
        l.unload(1);
        assert_eq!(
            used(&l),
            0,
            "round {round}: the two numbers are absent: their rows stay parked (placeholders are no rows in use)"
        );
    }
}
