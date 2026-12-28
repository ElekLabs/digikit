//! Work of a service that outlives a call (a load, a save): a service says whether it has any ([`Work`], required by [`Recipe`]), and one that does is unloaded in
//! the middle of it.
use super::*;
use crate::provider_driver::{Provided, Recipe};
use dkrt_abi::provider::Provider;

/// What of a service goes on after a call.
pub enum Work {
    /// Nothing does: why.
    Nothing(&'static str),
    /// It does: how a test starts it, with module `a` loaded. `Err`: why the host cannot start it on the device of the run.
    Outlives(fn(&FakeCore) -> Result<(), &'static str>),
}

/// The UI passes within which the work must have ended once its module is gone.
pub(super) const PASSES: u32 = 64;

/// The module goes while the service's work runs. The work ends within [`PASSES`] passes (`can_stop` then says so, and the memory may be freed), the pools and the
/// service's view are back at their start, and nothing is written after it.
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
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    if let Err(why) = l.core.within(|| start(&l.core)) {
        return not_applicable(R::name(), "work that outlives a call", why);
    }
    let may_stop = || {
        l.core
            .within(|| crate::subject::<R::P, _>(|s| Provider::can_stop(s, &l.core)))
    };
    assert_eq!(
        may_stop(),
        Err(E_BUSY),
        "{} ({}): the work does not run",
        f.name,
        profile(f)
    );
    l.unload(0);
    let ended = (0..PASSES).any(|_| {
        l.pass();
        may_stop().is_ok()
    });
    assert!(
        ended,
        "{} ({}): still busy {PASSES} passes after its module left",
        f.name,
        profile(f)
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
