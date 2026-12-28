use super::*;
use crate::State;
use SeamCall::*;

fn count(calls: &[SeamCall], c: SeamCall) -> usize {
    calls.iter().filter(|&&x| x == c).count()
}

#[test]
fn rows_are_vacated_after_detach_and_before_the_entries_are_restored() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.clear();
    pm.unload(id(2)).unwrap();
    assert_eq!(probe.vacated(), ids(&[2, 1]));
    assert_eq!(probe.quiet_asks(), ids(&[2, 1]));
    let calls = probe.calls();
    assert!(before(&calls, Detach(id(2)), Restore(id(2))));
    assert!(before(&calls, Stop(id(2)), Free(id(2))));
}

/// A service's `stop` (the machines service rebuilds the selection view in it) comes after its rows are vacated, so the view is built from rows that no longer point into the file.
#[test]
fn a_package_is_vacated_before_its_stop_is_called() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.clear();
    pm.unload(id(2)).unwrap();
    assert!(probe.vacated_before(id(2), Stop(id(2))));
    assert!(probe.vacated_before(id(1), Stop(id(1))));
}

#[test]
fn rows_that_are_not_idle_keep_the_take_down_pending_in_retiring() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.clear();
    probe.wait_quiet(id(2), 2);
    let busy = LifecycleError::Busy {
        package: id(2),
        task: None,
    };
    assert_eq!(err(pm.unload(id(2))), busy);
    assert!(pm.live().contains(id(2)));
    assert_eq!(err(pm.retry_pending()), busy);
    // nothing else runs while the rows wait
    assert_eq!(
        err(pm.unload(id(1))),
        LifecycleError::RestorePending { package: id(2) }
    );
    let r = pm.retry_pending().unwrap();
    assert_eq!(taken(&r), ids(&[2, 1]));
    assert!(r.restart_needed().is_empty());
    assert!(pm.live().is_empty());
}

#[test]
fn a_retry_in_retiring_runs_the_wait_alone() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.clear();
    probe.wait_quiet(id(2), 2);
    let _ = pm.unload(id(2));
    let _ = pm.retry_pending();
    pm.retry_pending().unwrap();
    let calls = probe.calls();
    for once in [
        Detach(id(2)),
        Deactivate(id(2)),
        Restore(id(2)),
        Stop(id(2)),
        Unbind(id(2)),
        Free(id(2)),
    ] {
        assert_eq!(count(&calls, once), 1, "{once:?} in {calls:?}");
    }
    assert_eq!(probe.vacated(), ids(&[2, 1]));
    // the wait itself was asked three times
    assert_eq!(
        probe.quiet_asks().iter().filter(|&&p| p == id(2)).count(),
        3
    );
}

#[test]
fn a_reload_waits_for_the_rows_before_it_brings_the_closure_up() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.clear();
    probe.wait_quiet(id(2), 1);
    assert!(pm.reload(id(2)).is_err());
    assert_eq!(count(&probe.calls(), Start(id(2))), 0);
    pm.retry_pending().unwrap();
    assert!(pm.live().contains(id(2)));
    assert_eq!(count(&probe.calls(), Start(id(2))), 1);
    assert_eq!(count(&probe.calls(), ExportState(id(2))), 1);
}

#[test]
fn rows_that_never_become_idle_retain_the_memory_and_free_the_manager() {
    let (mut pm, probe) = world(&[reference(), user(2), Pkg::module(3)]);
    pm.load(id(2)).unwrap();
    probe.clear();
    probe.stick(id(2));
    let r = pm.unload(id(2)).unwrap();
    assert_eq!(taken(&r), ids(&[2, 1]));
    assert_eq!(r.restart_needed().as_slice(), ids(&[2]));
    let calls = probe.calls();
    assert_eq!(count(&calls, Retain(id(2))), 1);
    assert_eq!(count(&calls, Free(id(2))), 0);
    assert!(before(&calls, Unbind(id(2)), Retain(id(2))));
    assert!(pm.live().is_empty());
    // the manager takes the next operations
    pm.load(id(3)).unwrap();
    pm.unload(id(3)).unwrap();
}

#[test]
fn a_package_whose_start_failed_has_no_rows_to_wait_for() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    probe.fail(Start(id(2)), dkrt_sdk::E_BUSY);
    assert!(pm.load(id(2)).is_err());
    assert!(!probe.quiet_asks().contains(&id(2)));
    assert!(probe.calls().contains(&Free(id(2))));
}

#[test]
fn a_started_package_is_retiring_until_its_rows_are_idle() {
    let (mut pm, probe) = world(&[reference(), user(2)]);
    pm.load(id(2)).unwrap();
    probe.wait_quiet(id(2), 1);
    let _ = pm.unload(id(2));
    assert!(State::Draining > State::RestorePending);
    assert_eq!(pm.retry_pending().map(|r| taken(&r)), Ok(ids(&[2, 1])));
}
