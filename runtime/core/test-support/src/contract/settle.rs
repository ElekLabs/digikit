//! The case that a settle over the live set changes nothing.
use super::*;

/// `settle_over_the_live_set_changes_nothing`: `settle` is idempotent. A reload runs it again over the modules that are loaded (the new file's keys are in the old one's slot); with modules A and B
/// loaded, one run or two over the live set leave everything the service holds as it was, so the numbers of loaded modules do not move.
pub(super) fn settle_over_the_live_set_changes_nothing<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
    let before = l.snapshot();
    for run in 0..2 {
        l.settle_over(&[&f.a, &f.b]);
        expect(
            &std::format!("settle over the live set (run {run}) changed what the service holds"),
            f,
            &before,
            &l.snapshot(),
        );
    }
    l.unload(1);
    l.unload(0);
}
