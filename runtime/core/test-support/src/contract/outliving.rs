//! Work of a service that outlives a call (a load, a save): a service says whether it has any ([`Work`], required by [`Recipe`]), and one that does is unloaded in
//! the middle of it. The leaving is the real `PackageManager`'s, over its recording seams but for the calls into the code of the two packages.
mod leaving_host;

use super::*;
use crate::provider_driver::{Provided, Recipe};
use dkrt_abi::provider::Provider;
use leaving_host::{manager_over, MODULE, SERVICE};

/// What of a service goes on after a call.
pub enum Work {
    /// Nothing does: why.
    Nothing(&'static str),
    /// It does: how a test starts it, with module `a` loaded. `Err`: why the host cannot start it on the device of the run.
    Outlives(fn(&FakeCore) -> Result<(), &'static str>),
}

/// The UI passes within which the service must be gone once its module is.
pub(super) const PASSES: u32 = 64;

/// The service leaves in the same take-down as its one module, while its work runs: the module goes first, the tick of the service runs until the work has ended,
/// and within [`PASSES`] passes the service is stopped and its memory free. The pools and the service's view are back at their start, and nothing is written after it.
pub fn unload_in_the_middle_of_its_work<R: Recipe>(f: &Fixture) {
    let start = match R::WORK {
        Work::Nothing(why) => {
            return not_applicable(R::name(), "work that outlives a call", why);
        }
        Work::Outlives(start) => start,
    };
    let _g = locked();
    let l = Lifecycle::<Provided<R>>::new(f);
    let before = l.snapshot();
    let mut pm = manager_over(&l);
    pm.load(MODULE).unwrap();
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    if let Err(why) = l.core.within(|| start(&l.core)) {
        return not_applicable(R::name(), "work that outlives a call", why);
    }
    assert_eq!(
        l.core
            .within(|| crate::subject::<R::P, _>(|s| Provider::can_stop(s, &l.core))),
        Err(E_BUSY),
        "{} ({}): the work does not run",
        f.name,
        profile(f)
    );
    // both, the module first: the take-down that asks no `can_stop` first (a failed DSP part, the live job after its check)
    let mut left = pm.take_down_closure(SERVICE).is_ok();
    for _ in 0..PASSES {
        if left {
            break;
        }
        if pm.host().ticks() {
            l.pass();
        }
        left = pm
            .step()
            .is_some_and(|r| r.pending().is_none() && r.restart_needed().is_empty());
    }
    assert!(
        left && pm.state_of(SERVICE).is_none() && pm.state_of(MODULE).is_none(),
        "{} ({}): not free {PASSES} passes after its module left with work begun: {:?}",
        f.name,
        profile(f),
        pm.state_of(SERVICE)
    );
    let after = l.snapshot();
    expect_small(
        "after an unload in the middle of its work",
        f,
        &before,
        &after,
    );
    for _ in 0..PASSES {
        l.pass();
    }
    expect("it writes after its work ended", f, &after, &l.snapshot());
}
