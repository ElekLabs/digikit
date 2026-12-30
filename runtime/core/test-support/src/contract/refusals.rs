//! The cases that a refusal leaves nothing.
use super::outliving::PASSES;
use super::*;

/// `a_refused_commit_leaves_nothing`: a refused commit, then the loader's `remove`, leaves the state as it was. A row that was used and released holds the service's free values and a
/// row that never was holds 0, so the state "as it was" is taken after one load and unload of `A` (the rows `bad` claims are the ones `A` released).
pub fn a_refused_commit_leaves_nothing<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    l.unload(0);
    let before = l.snapshot();
    let r = l.load(0, &f.bad);
    assert_ne!(
        r, OK,
        "{}: the module that must be refused is accepted",
        f.name
    );
    expect("a refused commit left something", f, &before, &l.snapshot());
    // with a module loaded the refusal of another leaves that module alone
    assert_eq!(l.load(1, &f.b), OK);
    assert_eq!(l.load(0, &f.a), OK);
    l.unload(0);
    let with_b = l.snapshot();
    assert_ne!(l.load(0, &f.bad), OK);
    expect(
        "a refused commit changed a loaded module's state",
        f,
        &with_b,
        &l.snapshot(),
    );
    l.unload(1);
}

/// `teardown_refusal_leaves_no_residue`: `teardown_refusal` of a module that is loaded is `OK` or `E_RELOAD_ROUTED` (a module's own state, never a refusal for another record), and once the
/// module is unloaded it is `OK`: an unload leaves nothing that holds up the reload of the record's next module.
pub fn teardown_refusal_leaves_no_residue<S: Subject>(f: &Fixture) {
    let l = Lifecycle::<S>::new(f);
    assert_eq!(l.load(0, &f.a), OK, "{}: module A is refused", f.name);
    let r = unsafe { l.driver.teardown_refusal(&l.core, 1) };
    assert!(
        r == OK || r == dkrt_sdk::E_RELOAD_ROUTED,
        "{}: teardown_refusal answers {r} for a loaded module",
        f.name
    );
    assert_eq!(
        unsafe { l.driver.teardown_refusal(&l.core, 2) },
        OK,
        "{}: teardown_refusal refuses record 1, which holds no module",
        f.name
    );
    l.unload(0);
    // work the module started (a load) ends over a few passes
    let gone = (0..PASSES).any(|_| {
        let answer = unsafe { l.driver.teardown_refusal(&l.core, 1) };
        if answer != OK {
            l.pass();
        }
        answer == OK
    });
    assert!(
        gone,
        "{}: teardown_refusal still refuses after the unload",
        f.name
    );
}

/// `a_refusal_during_apply_leaves_nothing`: a commit refused while the records are applied (`bad_late`: some rows are written, then a record is refused), then the loader's undo, leaves what the
/// unload of a module that wrote the same rows leaves (`same_but_ok`: it loads, then unloads; the rows it wrote hold the service's free values, as the undone ones
/// must). The words that turn a row off are not compared: the undo of a row that was never published sends none. The capacity counts and the service's view are those
/// of the start. The same with another module loaded, which the refusal leaves alone  (`Late::beside_b`).
pub fn a_refusal_during_apply_leaves_nothing<S: Subject>(f: &Fixture) {
    let Some(late) = &f.bad_late else {
        not_applicable(f.name, "a commit refused while its records are applied", "the service has no such path: its `check` covers every limit its `apply` has (`bad_late`)");
        return;
    };
    for with_b in [false, true] {
        if with_b && !late.beside_b {
            not_applicable(
                f.name,
                "the same refusal beside module B",
                "the rows of the late module do not fit beside B (`Late::beside_b`)",
            );
            continue;
        }
        let setup = |l: &Lifecycle<S>| {
            if with_b {
                assert_eq!(l.load(1, &f.b), OK, "{}: module B is refused", f.name);
            }
        };
        let l = Lifecycle::<S>::new(f);
        setup(&l);
        let before = l.snapshot();
        let ok = l.load(0, &late.same_but_ok);
        let at = l.at.get();
        assert_eq!(
            ok, OK,
            "{}: the reference of the late refusal is refused at {at}",
            f.name
        );
        l.unload(0);
        // (a service that parks the rows of absent modules writes MISSING for a number once its row is parked, at its tick: the refused module has no row of its own)
        if f.parks_rows {
            unsafe { l.driver.tick(&l.core, dkrt_abi::service::tick_phase::LAST) };
        }
        let reference = l.snapshot();
        expect_small("the reference of the late refusal", f, &before, &reference);

        let l = Lifecycle::<S>::new(f);
        setup(&l);
        let r = l.load(0, &late.bad);
        assert_ne!(
            r, OK,
            "{}: the module that must be refused during apply is accepted",
            f.name
        );
        assert!(
            l.applied.get() > 0,
            "{}: the module is refused before any record was applied (error {r})",
            f.name
        );
        if f.parks_rows {
            unsafe { l.driver.tick(&l.core, dkrt_abi::service::tick_phase::LAST) };
        }
        let refused = l.snapshot();
        expect_small("a refusal during apply", f, &before, &refused);
        // (a service that parks the rows of an absent module keeps the voice row of the module that unloaded: only the placeholder rows' bytes are left out of the compare)
        let (reference_cmp, refused_cmp) = (
            reference.without_placeholders(&f.rows),
            refused.without_placeholders(&f.rows),
        );
        if let Err(d) = reference_cmp.same_after_unload(&refused_cmp, false) {
            panic!(
                "{} ({}): the undo of a refusal during apply differs from an unload of the same rows{}\n{d}",
                f.name,
                profile(f),
                if with_b { " (beside B)" } else { "" }
            );
        }
        assert_eq!(
            l.load(0, &f.a),
            OK,
            "{}: module A is refused after the refusal",
            f.name
        );
        l.unload(0);
        if with_b {
            l.unload(1);
        }
    }
}
