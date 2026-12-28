//! The way out of a package when each step answers "not yet": `step` alone ends it, the free is last and after the readers, and every other package goes on. A step
//! that does not end holds the package for a restart and blocks nothing else.
use super::*;
use crate::fake::ATTACH_LIMIT;
use crate::{State, HELD_ASK_EVERY};
use SeamCall::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wait {
    Detach,
    Restore,
    Quiet,
    Stop,
    Free,
}

const WAITS: [Wait; 5] = [
    Wait::Detach,
    Wait::Restore,
    Wait::Quiet,
    Wait::Stop,
    Wait::Free,
];

fn script(probe: &Probe, wait: Wait, p: PackageId, times: usize) {
    match wait {
        Wait::Detach => probe.pending_detach(p, times),
        Wait::Restore => probe.busy_restore(p, times),
        Wait::Quiet => probe.wait_quiet(p, times),
        Wait::Stop => probe.pending_stop(p, times),
        Wait::Free => probe.pending_free(p, times),
    }
}

/// `ref` and its consumers 2 (which leaves) and 3 (which stays); 4 is not loaded yet.
fn bench() -> (FakeManager, Probe) {
    let (mut pm, probe) = world(&[reference(), user(2), user(3), user(4)]);
    pm.load(id(2)).unwrap();
    pm.load(id(3)).unwrap();
    probe.clear();
    (pm, probe)
}

fn for_package(calls: &[SeamCall], p: u8) -> Vec<SeamCall> {
    let p = id(p);
    calls
        .iter()
        .copied()
        .filter(|c| [Detach(p), Restore(p), Stop(p), Unbind(p), Free(p)].contains(c))
        .collect()
}

/// A package that is gone holds nothing and was freed last, after its rows were idle and after its stop.
fn assert_gone(pm: &FakeManager, probe: &Probe, p: u8) {
    assert!(pm.state_of(id(p)).is_none());
    assert!(!pm.live().contains(id(p)));
    assert!(!pm.restart_needed(id(p)));
    let calls = probe.calls();
    let mine = for_package(&calls, p);
    assert_eq!(mine.last(), Some(&Free(id(p))), "{mine:?}");
    assert!(before(&calls, Restore(id(p)), Stop(id(p))), "{calls:?}");
    assert!(probe.idle_before(id(p), Stop(id(p))), "{calls:?}");
    assert!(probe.vacated_before(id(p), Restore(id(p))));
}

#[test]
fn step_alone_ends_a_way_out_whatever_step_waits_and_for_how_long() {
    for wait in WAITS {
        for times in 0..3 {
            let (mut pm, probe) = bench();
            script(&probe, wait, id(2), times);
            let asked = pm.unload(id(2));
            assert_eq!(asked.is_ok(), times == 0, "{wait:?} {times}");
            if times > 0 {
                // while it leaves, another operation is refused and changes nothing
                let calls = probe.calls();
                for refused in [pm.load(id(4)), pm.unload(id(3)), pm.reload(id(3))] {
                    assert_eq!(
                        err(refused),
                        LifecycleError::RestorePending { package: id(2) },
                        "{wait:?} {times}"
                    );
                }
                assert_eq!(probe.calls(), calls, "{wait:?} {times}");
                for _ in 1..times {
                    let r = pm.step().expect("it leaves");
                    assert_eq!(r.pending(), Some(id(2)), "{wait:?} {times}");
                }
                let r = pm.step().expect("it leaves");
                assert_eq!(taken(&r), ids(&[2]), "{wait:?} {times}");
                assert_eq!(r.pending(), None);
            }
            assert!(pm.step().is_none(), "{wait:?} {times}");
            assert_gone(&pm, &probe, 2);
            // every other package goes on
            assert_eq!(pm.state_of(id(3)), Some(State::Active));
            pm.load(id(4)).unwrap();
            pm.reload(id(3)).unwrap();
            pm.unload(id(4)).unwrap();
            assert_eq!(live(&pm, &[1, 2, 3, 4]), [1, 3], "{wait:?} {times}");
        }
    }
}

#[test]
fn a_reload_is_finished_by_step_and_brings_the_package_back() {
    for wait in WAITS {
        for times in 1..3 {
            let (mut pm, probe) = bench();
            script(&probe, wait, id(2), times);
            assert!(pm.reload(id(2)).is_err(), "{wait:?}");
            for _ in 0..times {
                pm.step().expect("it leaves");
            }
            assert_eq!(pm.state_of(id(2)), Some(State::Active), "{wait:?} {times}");
            assert!(pm.step().is_none());
        }
    }
}

#[test]
fn a_step_that_does_not_end_holds_the_package_and_nothing_else_waits_for_it() {
    for wait in WAITS {
        let (mut pm, probe) = bench();
        script(&probe, wait, id(2), ATTACH_LIMIT as usize + 3);
        assert!(pm.unload(id(2)).is_err());
        for pass in 0..ATTACH_LIMIT {
            let r = pm.step().expect("it leaves");
            assert!(r.restart_needed().is_empty(), "{wait:?} {pass}");
        }
        let r = pm.step().expect("it leaves");
        assert_eq!(r.restart_needed().as_slice(), ids(&[2]), "{wait:?}");
        assert_eq!(r.pending(), None);
        assert!(pm.restart_needed(id(2)));
        // it keeps what it has and what it needs
        assert!(pm.live().contains(id(2)));
        assert!(!probe.calls().contains(&Unbind(id(2))) || wait == Wait::Free);
        assert_eq!(
            err(pm.unload(id(2))),
            LifecycleError::RestartNeeded { package: id(2) }
        );
        // everything else loads, reloads and unloads
        pm.load(id(4)).unwrap();
        pm.reload(id(3)).unwrap();
        pm.unload(id(3)).unwrap();
        pm.unload(id(4)).unwrap();
        assert_eq!(live(&pm, &[1, 2, 3, 4]), [1, 2], "{wait:?}");
        // one that does end after all is gone
        let r = (0..4 * HELD_ASK_EVERY)
            .find_map(|_| pm.step().filter(|r| !r.taken_down().is_empty()))
            .expect("the last wait ends");
        assert_eq!(taken(&r), ids(&[2]), "{wait:?}");
        assert!(!pm.restart_needed(id(2)));
        assert!(pm.step().is_none(), "{wait:?}");
    }
}

#[test]
fn a_service_that_a_held_package_needs_stays_and_the_rest_of_the_take_down_goes_on() {
    let (mut pm, probe) = world(&[
        reference(),
        Pkg::service(2, "other", V1),
        Pkg::module(3).needs("ref", V1),
        Pkg::module(4).needs("other", V1).needs("ref", V1),
    ]);
    pm.load(id(3)).unwrap();
    pm.load(id(4)).unwrap();
    probe.pending_stop(id(3), 1000);
    // the closure of `ref`: both modules, then the services
    assert!(pm.unload(id(1)).is_err());
    for _ in 0..=ATTACH_LIMIT {
        pm.step();
    }
    assert!(pm.restart_needed(id(3)));
    assert_eq!(live(&pm, &[1, 2, 3, 4]), [1, 3]);
    assert_eq!(
        err(pm.unload(id(1))),
        LifecycleError::RestartNeeded { package: id(3) }
    );
}

#[test]
fn a_boot_goes_on_past_a_package_whose_memory_is_not_free_yet() {
    let (mut pm, probe) = world(&[reference(), user(2), user(3)]);
    probe.fail(Activate(id(2)), dkrt_sdk::E_INIT);
    probe.pending_free(id(2), 2);
    let r = pm.boot(&ids(&[2, 3])).unwrap();
    assert_eq!(pm.state_of(id(3)), Some(State::Active));
    assert_eq!(r.pending(), Some(id(2)));
    pm.step().expect("it leaves");
    pm.step().expect("it leaves");
    assert!(pm.step().is_none());
    assert_eq!(live(&pm, &[1, 2, 3]), [1, 3]);
}

#[test]
fn a_claim_goes_back_when_nothing_of_the_package_can_use_it() {
    let used = |pm: &FakeManager| {
        let mut out = [dkrt_fit::ledger::PoolReport::EMPTY; 4];
        pm.ledger().report(&mut out);
        out[0].used()
    };
    for wait in [
        Wait::Detach,
        Wait::Restore,
        Wait::Quiet,
        Wait::Stop,
        Wait::Free,
    ] {
        let (mut pm, probe) = world(&[reference(), user(2).wants(1, "slots", 3), user(3)]);
        pm.load(id(2)).unwrap();
        pm.load(id(3)).unwrap();
        script(&probe, wait, id(2), 1);
        assert!(pm.unload(id(2)).is_err(), "{wait:?}");
        // only a wait for its memory comes after the stop
        let held = if wait == Wait::Free { 0 } else { 3 };
        assert_eq!(used(&pm), held, "{wait:?}");
        pm.step().expect("it leaves");
        assert_eq!(used(&pm), 0, "{wait:?}");
    }
}

/// Holds package 2 in its stop: `unload` and the passes up to the limit.
fn hold_in_stop(pm: &mut FakeManager, probe: &Probe, times: usize) {
    probe.pending_stop(id(2), times);
    assert!(pm.unload(id(2)).is_err());
    for _ in 0..=ATTACH_LIMIT {
        pm.step().expect("it leaves");
    }
    assert!(pm.restart_needed(id(2)));
}

#[test]
fn a_held_package_is_asked_once_in_an_interval_and_costs_nothing_between() {
    let (mut pm, probe) = bench();
    hold_in_stop(&mut pm, &probe, 1000);
    probe.clear();
    let asked = (0..3 * HELD_ASK_EVERY)
        .filter(|_| pm.step().is_some())
        .count();
    assert_eq!(asked, 3);
    assert_eq!(probe.calls(), [Stop(id(2)); 3]);
}

#[test]
fn a_load_a_reload_and_an_unload_succeed_while_another_package_waits_for_its_attach() {
    let (mut pm, probe) = bench();
    probe.pending_attach(id(4), 3);
    let r = pm.load(id(4)).unwrap();
    assert_eq!(r.attaching().as_slice(), ids(&[4]));
    pm.unload(id(3)).unwrap();
    pm.load(id(3)).unwrap();
    pm.reload(id(2)).unwrap();
    assert_eq!(pm.state_of(id(4)), Some(State::Attaching));
    let brought = (0..4).find_map(|_| pm.step().filter(|r| !r.brought_up().is_empty()));
    assert_eq!(
        brought.expect("it attaches").brought_up().as_slice(),
        ids(&[4])
    );
    assert_eq!(live(&pm, &[1, 2, 3, 4]), [1, 2, 3, 4]);
}

#[test]
fn a_service_that_waits_by_itself_is_ended_by_step_and_a_load_brings_it_up_again() {
    let (mut pm, probe) = bench();
    pm.unload(id(2)).unwrap();
    pm.unload(id(3)).unwrap();
    pm.load(id(2)).unwrap();
    pm.unload(id(2)).unwrap();
    let (order, _) = pm.unneeded();
    if order.is_empty() {
        // the unload took the service with it
        assert_eq!(pm.state_of(id(1)), None);
    }
    pm.load(id(2)).unwrap();
    probe.pending_stop(id(1), 2);
    // the module leaves at once, its service waits
    assert!(pm.unload(id(2)).is_err());
    assert_eq!(pm.state_of(id(2)), None);
    pm.step().expect("it leaves");
    pm.step().expect("it leaves");
    assert!(pm.step().is_none());
    assert_eq!(pm.state_of(id(1)), None);
    pm.load(id(2)).unwrap();
    assert_eq!(live(&pm, &[1, 2]), [1, 2]);
}

#[test]
fn a_hold_in_the_middle_of_a_reload_brings_nothing_back_and_blocks_nothing_else() {
    let (mut pm, probe) = bench();
    probe.pending_stop(id(2), 1000);
    assert!(pm.reload(id(1)).is_err());
    let report = (0..=ATTACH_LIMIT)
        .find_map(|_| pm.step().filter(|r| !r.restart_needed().is_empty()))
        .expect("held");
    assert_eq!(report.restart_needed().as_slice(), ids(&[2]));
    assert_eq!(
        report.refused().first().map(|r| r.reason),
        Some(LifecycleError::RestartNeeded { package: id(2) })
    );
    assert!(report.brought_up().is_empty());
    // the service the held package needs stays; the other consumer left before the service could
    assert_eq!(live(&pm, &[1, 2, 3]), [1, 2]);
    pm.load(id(3)).unwrap();
    pm.load(id(4)).unwrap();
    pm.unload(id(4)).unwrap();
}

/// One UI pass as the runtime makes it: the ticks, then the manager's step.
fn pass(pm: &mut FakeManager, probe: &Probe) -> Option<crate::OperationReport> {
    probe.tick();
    pm.step()
}

/// The service `ref` and its one consumer, whose detach leaves the service `ticks` ticks of work.
fn working_bench(ticks: usize) -> (FakeManager, Probe) {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.work_on_detach(id(2), id(1), ticks);
    probe.clear();
    (pm, probe)
}

type TakeDown = fn(&mut FakeManager) -> Result<crate::OperationReport, LifecycleError>;

#[test]
fn a_service_ends_its_own_work_while_its_tick_runs_and_is_stopped_in_the_pass_it_says_yes() {
    // the three ways a service leaves in the same take-down as its last consumer
    let ways: [TakeDown; 3] = [
        |pm| pm.unload(id(2)),
        |pm| pm.unload(id(1)),
        |pm| pm.reload(id(1)),
    ];
    for (way, take_down) in ways.into_iter().enumerate() {
        let (mut pm, probe) = working_bench(3);
        assert_eq!(
            err(take_down(&mut pm)),
            LifecycleError::Busy {
                package: id(1),
                task: None
            },
            "{way}"
        );
        // the consumer is gone; the service is still public and its tick runs
        assert_eq!(pm.state_of(id(2)), None, "{way}");
        assert_eq!(pm.state_of(id(1)), Some(State::Detaching), "{way}");
        assert!(probe.ticks(id(1)), "{way}");
        assert!(!probe.vacated().contains(&id(1)), "{way}");
        for _ in 0..2 {
            let r = pass(&mut pm, &probe).expect("it leaves");
            assert_eq!(r.pending(), Some(id(1)), "{way}");
            assert!(probe.ticks(id(1)), "{way}");
        }
        probe.clear();
        let r = pass(&mut pm, &probe).expect("its work ended");
        assert_eq!(r.pending(), None, "{way}");
        assert!(r.restart_needed().is_empty(), "{way}");
        // the yes and the deactivate are of one pass, nothing between them
        let calls = probe.calls();
        assert_eq!(
            position(&calls, CanStop(id(1))) + 1,
            position(&calls, Deactivate(id(1))),
            "{way}: {calls:?}"
        );
        assert!(before(&calls, Stop(id(1)), Free(id(1))), "{way}: {calls:?}");
        let back = (way == 2).then_some(State::Active);
        assert_eq!(pm.state_of(id(1)), back, "{way}");
    }
}

#[test]
fn a_service_whose_work_does_not_end_is_held_with_its_tick_running() {
    let (mut pm, probe) = working_bench(usize::MAX);
    assert!(pm.unload(id(2)).is_err());
    let held = (0..=ATTACH_LIMIT)
        .find_map(|_| pass(&mut pm, &probe).filter(|r| !r.restart_needed().is_empty()));
    assert_eq!(held.expect("held").restart_needed().as_slice(), ids(&[1]));
    assert_eq!(pm.state_of(id(1)), Some(State::Detaching));
    assert!(probe.ticks(id(1)));
    assert!(!probe.calls().contains(&Deactivate(id(1))));
}
