//! The walk over a load: fail each step in turn and find the world as it was before. The calls of the seams are not listed by hand: they are those a good load makes,
//! and `effect` must say of every seam call what it takes or gives back, so a new one does not compile until it is judged. The manager's own checks between the calls
//! are not seam calls: the declaration check has its own case here; `declare_resources` and `claim_wants` refuse only where the plan of the load, which has judged the
//! same pools before anything is taken (`a_load_that_does_not_fit_takes_no_step`), and the ledger disagree, which no seam can cause.

use super::super::*;
use super::{reference, user};
use crate::fake::Pkg;
use dkrt_abi::provider::Limit;
use dkrt_fit::ledger::{PoolReport, MAX_POOLS};
use dkrt_sdk::E_MISSING;
use std::collections::BTreeSet;
use SeamCall::*;

/// What a seam call leaves behind when it succeeds, or gives back.
enum Effect {
    Takes(Held, PackageId),
    GivesBack(Held, PackageId),
    /// Holds nothing; whether it can refuse.
    Nothing {
        can_fail: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Held {
    /// Arena memory.
    Memory,
    Imports,
    Object,
    /// Entries in firmware: the hooks and patches.
    Entries,
    Public,
    /// The services hold something for the consumer.
    Consumer,
}

fn effect(call: SeamCall) -> Effect {
    use Effect::{GivesBack, Nothing, Takes};
    match call {
        Place(p) => Takes(Held::Memory, p),
        Free(p) => GivesBack(Held::Memory, p),
        Link(p) => Takes(Held::Imports, p),
        Unbind(p) => GivesBack(Held::Imports, p),
        Start(p) => Takes(Held::Object, p),
        Stop(p) => GivesBack(Held::Object, p),
        Install(p) => Takes(Held::Entries, p),
        Restore(p) => GivesBack(Held::Entries, p),
        Activate(p) => Takes(Held::Public, p),
        Deactivate(p) => GivesBack(Held::Public, p),
        Attach(p) => Takes(Held::Consumer, p),
        Detach(p) => GivesBack(Held::Consumer, p),
        Admit(_) | ImportState(_) => Nothing { can_fail: true },
        // a retained package is one whose rows the firmware never let go: no load ends there
        ServicesUp | CanStop(_) | ExportState(_) | StartDsp(_) | Retain(_) => {
            Nothing { can_fail: false }
        }
    }
}

fn can_fail(call: SeamCall) -> bool {
    match effect(call) {
        Effect::Takes(..) => true,
        Effect::GivesBack(..) => false,
        Effect::Nothing { can_fail } => can_fail,
    }
}

/// What the seams hold after `calls`. `refused` answered with a fault, so its first occurrence took nothing.
fn held(calls: &[SeamCall], mut refused: Option<SeamCall>) -> BTreeSet<(Held, u8)> {
    let mut held = BTreeSet::new();
    for &call in calls {
        if refused == Some(call) {
            refused = None;
            continue;
        }
        match effect(call) {
            Effect::Takes(what, p) => {
                held.insert((what, p.0));
            }
            Effect::GivesBack(what, p) => {
                assert!(
                    held.remove(&(what, p.0)),
                    "{call:?} gave back what was not held"
                );
            }
            Effect::Nothing { .. } => {}
        }
    }
    held
}

/// Everything a load may change.
#[derive(PartialEq, Debug)]
struct Snapshot {
    live: Vec<u8>,
    states: [Option<crate::State>; 2],
    pinned: [bool; 2],
    ledger: Vec<PoolReport>,
    held: BTreeSet<(Held, u8)>,
}

fn snapshot(pm: &FakeManager, probe: &Probe, refused: Option<SeamCall>) -> Snapshot {
    let mut rows = [PoolReport::EMPTY; MAX_POOLS];
    let n = pm.ledger().report(&mut rows);
    Snapshot {
        live: live(pm, &[1, 2]),
        states: [pm.state_of(id(1)), pm.state_of(id(2))],
        pinned: [1, 2].map(|n| pm.graph().node(id(n)).unwrap().is_pinned()),
        ledger: rows[..n].to_vec(),
        held: held(&probe.calls(), refused),
    }
}

/// A module that claims units of its service's pool, a platform slot and a row of a shared table.
fn claiming_user() -> Pkg {
    user(2)
        .wants(1, "slots", 2)
        .takes("site")
        .shares("table", 4, 1)
}

/// A world with the modules' service up (`service_up`) or nothing up, and its snapshot.
fn start(pkgs: &[Pkg], service_up: bool) -> (FakeManager, Probe, Snapshot) {
    let (mut pm, probe) = world(pkgs);
    if service_up {
        pm.boot(&[id(1)]).unwrap();
    }
    let before = snapshot(&pm, &probe, None);
    (pm, probe, before)
}

/// The steps of a good load of module 2 that can refuse, in order.
fn steps(service_up: bool) -> Vec<SeamCall> {
    let (mut pm, probe, _) = start(&[reference(), claiming_user()], service_up);
    let past = (probe.calls().len(), probe.admitted().len());
    pm.load(id(2)).unwrap();
    let asked = probe.admitted()[past.1..]
        .iter()
        .map(|&p| Admit(p))
        .collect::<Vec<_>>();
    let calls = probe.calls().split_off(past.0);
    asked
        .into_iter()
        .chain(calls.into_iter().filter(|&c| can_fail(c)))
        .collect()
}

#[test]
fn a_load_that_fails_at_any_step_leaves_the_world_as_it_was() {
    for service_up in [false, true] {
        for step in steps(service_up) {
            let (mut pm, probe, before) = start(&[reference(), claiming_user()], service_up);
            probe.fail(step, E_MISSING);
            err(pm.load(id(2)));
            let after = snapshot(&pm, &probe, Some(step));
            assert_eq!(after, before, "{step:?}, service up: {service_up}");
            // and the same load then goes through
            pm.load(id(2)).unwrap();
        }
    }
}

/// The declaration check, between `start` and the claims: a module whose `start` declares what its header does not say is refused and leaves nothing.
#[test]
fn a_load_that_fails_the_declaration_check_leaves_the_world_as_it_was() {
    for service_up in [false, true] {
        let (mut pm, probe, before) = start(&[reference(), claiming_user()], service_up);
        pm.host.declares(id(2), std::vec![(7, Limit::Init)]);
        assert_eq!(
            err(pm.load(id(2))),
            LifecycleError::Declaration { package: id(2) }
        );
        assert_eq!(
            snapshot(&pm, &probe, None),
            before,
            "service up: {service_up}"
        );
        pm.host.declares(id(2), std::vec![]);
        pm.load(id(2)).unwrap();
    }
}

/// The later pass differs from the steps above in one point, which is today's behaviour: the module goes down with its consumers, and a service that this load brought
/// up stays up without one. The same load then works.
#[test]
fn an_attach_that_fails_on_a_later_pass_keeps_the_service_this_load_brought_up() {
    for service_up in [false, true] {
        let (mut pm, probe, before) = start(&[reference(), claiming_user()], service_up);
        probe.pending_attach(id(2), 1);
        pm.load(id(2)).unwrap();
        probe.fail(Attach(id(2)), E_MISSING);
        let taken = probe.calls().len();
        pm.step();
        assert!(probe.calls()[taken..].contains(&Attach(id(2))));
        let mut after = snapshot(&pm, &probe, None);
        // the first pass took the consumer in the log; a walk that fails leaves nothing attached
        assert!(after.held.remove(&(Held::Consumer, 2)));
        if service_up {
            assert_eq!(after, before);
        } else {
            assert_eq!(after.live, [1]);
            assert_eq!(after.states[1], None);
            assert!(after.held.iter().all(|&(_, p)| p == 1));
            assert!(after.ledger.iter().all(|pool| pool.used() == 0));
        }
        pm.load(id(2)).unwrap();
        pm.step();
        assert_eq!(live(&pm, &[1, 2]), [1, 2], "service up: {service_up}");
    }
}

/// A pool that is too small is refused by its name before any step takes anything.
#[test]
fn a_load_that_does_not_fit_takes_no_step() {
    for service_up in [false, true] {
        let (mut pm, probe, before) =
            start(&[reference(), user(2).wants(1, "slots", 5)], service_up);
        let taken = probe.calls().len();
        let refused = err(pm.load(id(2)));
        assert!(
            matches!(refused, LifecycleError::Short { package, .. } if package == id(2)),
            "{refused:?}"
        );
        assert!(probe.calls()[taken..].iter().all(|&c| !can_fail(c)));
        assert_eq!(snapshot(&pm, &probe, None), before);
    }
}
